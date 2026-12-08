pub(super) mod cone;
mod form;
pub(super) mod query;
mod render;

pub use render::render;

use std::time::{Duration, Instant};

use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};
use skytable_archive::{
    Cancel, Client, Error, GAIA_ROW_CAP, Mirrors, Position, Progress, Query, Resolver, XMatch,
};

use super::Workspace;
use crate::document::Document;
use crate::text;
use crate::widgets::{Submit, TextInput};
use form::ConeForm;
use query::{Failure, Fetched, Request, Step};

const ADQL_ROWS: usize = 8;
const TICK: Duration = Duration::from_secs(1);

/// The VizieR table a fresh archive panel searches: the 2MASS point source catalogue.
const DEFAULT_TABLE: &str = "II/246/out";

/// The network services the archive panel talks to.
#[derive(Clone)]
pub struct Services {
    pub gaia: Client,
    pub vizier: Client,
    pub names: Resolver,
    pub xmatch: XMatch,
    pub mirrors: Mirrors,
}

impl Services {
    pub fn live() -> Services {
        Services {
            gaia: Client::gaia(),
            vizier: Client::vizier(),
            names: Resolver::cds(),
            xmatch: XMatch::cds(),
            mirrors: Mirrors::vizier(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Service {
    Gaia,
    Vizier,
}

impl Service {
    fn file(self) -> &'static str {
        match self {
            Service::Gaia => "gaia",
            Service::Vizier => "vizier",
        }
    }
}

pub struct Archive {
    services: Services,
    pub(super) service: Service,
    pub(super) table: Entity<TextInput>,
    pub(super) looking_up: Option<u64>,
    lookups: u64,
    pub(super) cone: ConeForm,
    pub(super) adql: Entity<TextInput>,
    pub(super) limit: Entity<TextInput>,
    pub(super) adql_error: Option<String>,
    pub(super) limit_error: Option<String>,
    runs: u64,
    pub(super) running: Option<Running>,
    pub(super) outcome: Option<Outcome>,
}

pub(super) struct Running {
    id: u64,
    pub(super) step: Step,
    started: Instant,
    progress: Progress,
    cancel: Cancel,
}

impl Running {
    pub(super) fn detail(&self, now: Instant) -> String {
        let received = match self.step {
            Step::Downloading => self.progress.received(),
            Step::Sending | Step::Waiting(_) => None,
        };

        text::elapsed(now.saturating_duration_since(self.started), received)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    Opened {
        name: String,
        rows: usize,
        truncated: Option<u64>,
    },
    Failed(String),
    Cancelled,
}

impl Archive {
    pub fn new(
        services: Services,
        window: &Window,
        cx: &mut Context<Workspace>,
    ) -> (Self, Vec<Subscription>) {
        let cone = ConeForm::new(cx);
        let table = cx.new(|cx| {
            let mut input = TextInput::new(text::VIZIER_TABLE, cx).labelled();
            input.set_text(DEFAULT_TABLE, cx);
            input
        });
        let adql = cx.new(|cx| {
            TextInput::new(text::ADQL, cx)
                .labelled()
                .multiline(ADQL_ROWS)
        });
        let limit = cx.new(|cx| {
            let mut input = TextInput::new(text::LIMIT, cx).labelled();
            input.set_text(&Query::DEFAULT_LIMIT.to_string(), cx);
            input
        });

        let mut subscriptions: Vec<Subscription> = [&adql, &limit]
            .map(|input| {
                cx.subscribe_in(
                    input,
                    window,
                    |this: &mut Workspace, _, _: &Submit, window, cx| {
                        this.run_query(window, cx);
                    },
                )
            })
            .into();

        subscriptions.push(cx.subscribe_in(
            &cone.name,
            window,
            |this: &mut Workspace, _, _: &Submit, window, cx| {
                this.find_cluster(window, cx);
            },
        ));
        subscriptions.extend(cone.coordinates().into_iter().chain([&table]).map(|input| {
            cx.subscribe_in(
                input,
                window,
                |this: &mut Workspace, _, _: &Submit, window, cx| {
                    this.write_cone(window, cx);
                },
            )
        }));

        let archive = Self {
            services,
            service: Service::Gaia,
            table,
            looking_up: None,
            lookups: 0,
            cone,
            adql,
            limit,
            adql_error: None,
            limit_error: None,
            runs: 0,
            running: None,
            outcome: None,
        };

        (archive, subscriptions)
    }

    fn query(&mut self, cx: &mut Context<Workspace>) -> Option<Query> {
        let adql = self.adql.read(cx).text().trim().to_string();
        let limit = parse_limit(self.limit.read(cx).text());

        self.adql_error = adql.is_empty().then(|| text::NO_ADQL.to_string());
        self.limit_error = limit.is_none().then(text::bad_limit);

        for (input, error) in [
            (&self.adql, &self.adql_error),
            (&self.limit, &self.limit_error),
        ] {
            let error = error.clone().map(Into::into);
            input.update(cx, |input, cx| input.set_error(error, None, cx));
        }

        let limit = limit.filter(|_| !adql.is_empty())?;

        Some(Query::new(adql, limit))
    }
}

impl Workspace {
    pub(super) fn focus_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.archive.adql.read(cx).focus_handle(cx);
        focus.focus(window, cx);
    }

    pub(super) fn set_service(&mut self, service: Service, cx: &mut Context<Self>) {
        self.archive.service = service;
        cx.notify();
    }

    /// A cluster the table knows fills the form at once. Any other name goes to the Sesame
    /// resolver in the background.
    fn find_cluster(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.archive.cone.typed_name(cx);

        if let Some(cluster) = cone::resolve(&typed) {
            self.archive.cone.fill_cluster(cluster, cx);
            self.write_cone(window, cx);
            return;
        }

        if typed.is_empty() {
            self.archive.cone.fail(text::NO_CLUSTER.to_string(), cx);
            cx.notify();
            return;
        }

        self.look_up(typed, window, cx);
    }

    fn look_up(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let archive = &mut self.archive;
        archive.lookups += 1;
        let id = archive.lookups;
        archive.looking_up = Some(id);
        cx.notify();

        let resolver = archive.services.names.clone();
        let asked = name.clone();

        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn(async move { resolver.resolve(&asked) })
                .await;

            this.update_in(cx, |this, window, cx| {
                this.finish_look_up(id, &name, found, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_look_up(
        &mut self,
        id: u64,
        name: &str,
        found: Result<Option<Position>, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.archive.looking_up != Some(id) {
            return;
        }
        self.archive.looking_up = None;

        match found {
            Ok(Some(Position { ra, dec })) => {
                self.archive.cone.fill_object(ra, dec, cx);
                self.write_cone(window, cx);
            }
            Ok(None) => {
                self.archive.cone.fail(text::unknown_cluster(name), cx);
                cx.notify();
            }
            Err(error) => {
                self.archive.cone.fail(text::resolver_error(&error), cx);
                cx.notify();
            }
        }
    }

    fn write_cone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();

        let Some(cone) = self.archive.cone.cone(cx) else {
            return;
        };

        let adql = match self.archive.service {
            Service::Gaia => cone.adql(),
            Service::Vizier => {
                let table = self.archive.table.read(cx).text().trim().to_string();

                if table.is_empty() {
                    self.archive
                        .cone
                        .errors
                        .push(text::NO_VIZIER_TABLE.to_string());
                    return;
                }
                if self.archive.cone.refuse_cuts(&cone, cx) {
                    return;
                }

                cone.adql_vizier(&table)
            }
        };

        self.archive
            .adql
            .update(cx, |input, cx| input.set_text(&adql, cx));
        self.focus_query(window, cx);
    }

    fn run_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.archive.running.is_some() {
            return;
        }

        let archive = &mut self.archive;
        archive.outcome = None;
        cx.notify();

        let Some(query) = archive.query(cx) else {
            return;
        };

        archive.runs += 1;
        let id = archive.runs;
        let cancel = Cancel::new();
        let progress = Progress::new();
        archive.running = Some(Running {
            id,
            step: Step::Sending,
            started: cx.background_executor().now(),
            progress: progress.clone(),
            cancel: cancel.clone(),
        });

        let client = match archive.service {
            Service::Gaia => archive.services.gaia.clone(),
            Service::Vizier => archive.services.vizier.clone(),
        };

        let request = Request {
            id,
            client,
            query,
            name: format!("{}-{id}.fits", archive.service.file()),
            cancel,
            progress,
        };

        cx.spawn_in(window, async move |this, cx| {
            let fetched = query::fetch(&this, request, cx).await;

            this.update_in(cx, |this, window, cx| {
                this.finish_query(id, fetched, window, cx);
            })
            .ok();
        })
        .detach();

        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;

                let running = this.update(cx, |this, cx| {
                    let running = this.archive.running.as_ref().is_some_and(|r| r.id == id);
                    if running {
                        cx.notify();
                    }
                    running
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn cancel_query(&mut self, cx: &mut Context<Self>) {
        let Some(running) = self.archive.running.take() else {
            return;
        };

        running.cancel.cancel();
        self.archive.outcome = Some(Outcome::Cancelled);
        cx.notify();
    }

    fn show_step(&mut self, id: u64, step: Step, cx: &mut Context<Self>) {
        if let Some(running) = self
            .archive
            .running
            .as_mut()
            .filter(|running| running.id == id)
        {
            running.step = step;
            cx.notify();
        }
    }

    fn finish_query(
        &mut self,
        id: u64,
        fetched: Result<Fetched, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .archive
            .running
            .as_ref()
            .is_none_or(|running| running.id != id)
        {
            return;
        }
        self.archive.running = None;

        let outcome = match fetched {
            Ok(Fetched {
                loaded,
                limit,
                truncated,
            }) => {
                let name = loaded.dataset.name.clone();
                let rows = loaded.dataset.table.rows();
                let retired = self.retired.clone();
                let doc = cx.new(|_| Document::new(loaded, retired));
                self.add(doc, window, cx);

                Outcome::Opened {
                    name,
                    rows,
                    truncated: truncated.then_some(limit),
                }
            }
            Err(Failure::Cancelled) => Outcome::Cancelled,
            Err(failure) => Outcome::Failed(failure.message()),
        };

        self.archive.outcome = Some(outcome);
        cx.notify();
    }
}

fn parse_limit(typed: &str) -> Option<u64> {
    let digits: String = typed
        .chars()
        .filter(|&c| !c.is_whitespace() && c != '.')
        .collect();

    digits
        .parse()
        .ok()
        .filter(|limit| (1..=GAIA_ROW_CAP).contains(limit))
}
