pub(super) mod query;
mod render;

pub use render::render;

use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};
use skytable_archive::{Cancel, Client, Query};

use super::Workspace;
use crate::document::Document;
use crate::text;
use crate::widgets::{Submit, TextInput};
use query::{Failure, Fetched, Step};

const DEFAULT_LIMIT: u64 = 2000;
const ADQL_ROWS: usize = 8;

const EXAMPLE: &str = "SELECT source_id, ra, dec, parallax, pmra, pmdec, phot_g_mean_mag, bp_rp
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(
    POINT('ICRS', ra, dec),
    CIRCLE('ICRS', 56.75, 24.1167, 0.5))
  AND phot_g_mean_mag < 15";

pub struct Archive {
    client: Client,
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
    cancel: Cancel,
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
        client: Client,
        window: &Window,
        cx: &mut Context<Workspace>,
    ) -> (Self, Vec<Subscription>) {
        let adql = cx.new(|cx| {
            TextInput::new(text::ADQL, cx)
                .labelled()
                .multiline(ADQL_ROWS)
        });
        let limit = cx.new(|cx| {
            let mut input = TextInput::new(text::LIMIT, cx).labelled();
            input.set_text(&DEFAULT_LIMIT.to_string(), cx);
            input
        });

        let subscriptions = [&adql, &limit]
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

        let archive = Self {
            client,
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
        self.limit_error = limit.is_none().then(|| text::BAD_LIMIT.to_string());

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

    fn use_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.archive
            .adql
            .update(cx, |input, cx| input.set_text(EXAMPLE, cx));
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
        archive.running = Some(Running {
            id,
            step: Step::Sending,
            cancel: cancel.clone(),
        });

        let client = archive.client.clone();
        let name = format!("gaia-{id}.fits");

        cx.spawn_in(window, async move |this, cx| {
            let fetched = query::fetch(&this, id, client, query, name, cancel, cx).await;

            this.update_in(cx, |this, window, cx| {
                this.finish_query(id, fetched, window, cx);
            })
            .ok();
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

    digits.parse().ok().filter(|&limit| limit > 0)
}
