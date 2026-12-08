mod job;
mod mirror;
mod remote;
mod render;

pub use render::render;

use std::sync::Arc;

use gpui::{App, AppContext, Context, Entity, EntityId, Subscription, Window};
use skytable_archive::{Mirrors, XMATCH_RADIUS_MAX, XMatch};
use skytable_core::plot::sky;
use skytable_core::table::Table;
use skytable_xmatch::{Error, Mode};

use super::Workspace;
use super::menu::Field;
use crate::document::{Dataset, Document};
use crate::text;
use crate::widgets::{Submit, TextInput};
use job::{Against, Cancels, Failure, Input, Joined, Request};

const DEFAULT_RADIUS: &str = "1,0";
const DEFAULT_PREFIX: &str = "b";

/// The VizieR table a fresh panel matches against: the 2MASS point source catalogue.
const DEFAULT_CATALOGUE: &str = "II/246/out";

/// Where table B comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Partner {
    Table,
    Vizier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    A,
    B,
}

impl Operand {
    pub const BOTH: [Operand; 2] = [Operand::A, Operand::B];

    fn index(self) -> usize {
        self as usize
    }

    fn letter(self) -> &'static str {
        match self {
            Operand::A => "A",
            Operand::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coordinate {
    Lon,
    Lat,
}

impl Coordinate {
    pub const BOTH: [Coordinate; 2] = [Coordinate::Lon, Coordinate::Lat];

    fn index(self) -> usize {
        self as usize
    }

    fn noun(self) -> &'static str {
        match self {
            Coordinate::Lon => "longitud",
            Coordinate::Lat => "latitud",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Table(Operand),
    Column(Operand, Coordinate),
}

impl Pick {
    pub const COUNT: usize = 6;

    pub fn index(self) -> usize {
        match self {
            Pick::Table(operand) => operand.index(),
            Pick::Column(operand, coordinate) => 2 + operand.index() * 2 + coordinate.index(),
        }
    }
}

#[derive(Default)]
struct Choice {
    table: Option<EntityId>,
    columns: [Option<String>; 2],
}

#[derive(Default)]
pub(super) struct Errors {
    pub(super) tables: [Option<String>; 2],
    pub(super) columns: [[Option<String>; 2]; 2],
    pub(super) radius: Option<String>,
    pub(super) prefix: Option<String>,
    pub(super) catalogue: Option<String>,
}

pub struct Crossmatch {
    choices: [Choice; 2],
    service: XMatch,
    mirrors: Mirrors,
    pub(super) partner: Partner,
    pub(super) catalogue: Entity<TextInput>,
    pub(super) mode: Mode,
    pub(super) outer: bool,
    pub(super) radius: Entity<TextInput>,
    pub(super) prefix: Entity<TextInput>,
    pub(super) errors: Errors,
    runs: u64,
    pub(super) running: Option<Running>,
    pub(super) outcome: Option<Outcome>,
}

pub(super) struct Running {
    id: u64,
    cancels: Cancels,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    Opened {
        name: String,
        rows: usize,
        mode: Mode,
        matches: usize,
        mirror: Option<String>,
    },
    Failed(String),
    Cancelled,
}

pub(super) struct Chosen {
    pub(super) index: usize,
    pub(super) data: Arc<Dataset>,
    pub(super) columns: [Result<usize, Missing>; 2],
}

pub(super) enum Missing {
    Unset,
    Gone(String),
}

impl Crossmatch {
    pub fn new(
        service: XMatch,
        mirrors: Mirrors,
        window: &Window,
        cx: &mut Context<Workspace>,
    ) -> (Self, Vec<Subscription>) {
        let input = |label: &'static str, value: &str, cx: &mut Context<Workspace>| {
            cx.new(|cx| {
                let mut input = TextInput::new(label, cx).labelled();
                input.set_text(value, cx);
                input
            })
        };
        let radius = input(text::RADIUS, DEFAULT_RADIUS, cx);
        let prefix = input(text::PREFIX, DEFAULT_PREFIX, cx);
        let catalogue = input(text::CATALOGUE, DEFAULT_CATALOGUE, cx);

        let subscriptions = [&radius, &prefix, &catalogue]
            .map(|input| {
                cx.subscribe_in(
                    input,
                    window,
                    |this: &mut Workspace, _, _: &Submit, window, cx| {
                        this.run_crossmatch(window, cx);
                    },
                )
            })
            .into();

        let crossmatch = Self {
            choices: Default::default(),
            service,
            mirrors,
            partner: Partner::Table,
            catalogue,
            mode: Mode::Best,
            outer: false,
            radius,
            prefix,
            errors: Errors::default(),
            runs: 0,
            running: None,
            outcome: None,
        };

        (crossmatch, subscriptions)
    }

    fn show_input_errors(&self, cx: &mut Context<Workspace>) {
        for (input, error) in [
            (&self.radius, &self.errors.radius),
            (&self.prefix, &self.errors.prefix),
            (&self.catalogue, &self.errors.catalogue),
        ] {
            let error = error.clone().map(Into::into);
            input.update(cx, |input, cx| input.set_error(error, None, cx));
        }
    }
}

impl Workspace {
    /// The tables chosen for A and B, or None while no table is open. B is None
    /// when no other table is open.
    pub(super) fn operands(&self, cx: &App) -> Option<[Option<Chosen>; 2]> {
        if self.tables.is_empty() {
            return None;
        }

        let open = |id: EntityId| {
            self.tables
                .iter()
                .position(|table| table.doc.entity_id() == id)
        };
        let choices = &self.crossmatch.choices;

        let a = match choices[Operand::A.index()].table {
            Some(id) => open(id),
            None => Some(0),
        };
        let b = match choices[Operand::B.index()].table {
            Some(id) => open(id),
            None => (0..self.tables.len()).find(|&index| Some(index) != a),
        };

        let resolve = |operand: Operand, index: Option<usize>| {
            let index = index?;
            let data = self.tables[index].doc.read(cx).data.clone();
            let chosen = &choices[operand.index()].columns;
            let columns = Coordinate::BOTH
                .map(|coordinate| column(&data.table, coordinate, &chosen[coordinate.index()]));

            Some(Chosen {
                index,
                data,
                columns,
            })
        };

        Some([resolve(Operand::A, a), resolve(Operand::B, b)])
    }

    pub(super) fn focus_crossmatch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tables.is_empty() {
            let first = Field::Crossmatch(Pick::Table(Operand::A));
            self.fields[first.index()].focus(window, cx);
        }
    }

    pub(super) fn pick(&mut self, pick: Pick, index: usize, cx: &mut Context<Self>) {
        let Some(operands) = self.operands(cx) else {
            return;
        };

        match pick {
            Pick::Table(operand) => {
                let Some(table) = self.tables.get(index) else {
                    return;
                };

                let choice = &mut self.crossmatch.choices[operand.index()];
                choice.table = Some(table.doc.entity_id());
                choice.columns = Default::default();

                let errors = &mut self.crossmatch.errors;
                errors.tables[operand.index()] = None;
                errors.columns[operand.index()] = Default::default();
            }
            Pick::Column(operand, coordinate) => {
                let Some(chosen) = &operands[operand.index()] else {
                    return;
                };
                let Some(column) = chosen.data.table.columns().get(index) else {
                    return;
                };

                let choice = &mut self.crossmatch.choices[operand.index()];
                choice.table = Some(self.tables[chosen.index].doc.entity_id());
                choice.columns[coordinate.index()] = Some(column.name.clone());
                self.crossmatch.errors.columns[operand.index()][coordinate.index()] = None;
            }
        }

        cx.notify();
    }

    pub(super) fn set_partner(&mut self, partner: Partner, cx: &mut Context<Self>) {
        self.crossmatch.partner = partner;
        cx.notify();
    }

    pub(super) fn set_crossmatch_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.crossmatch.mode = mode;
        cx.notify();
    }

    pub(super) fn toggle_outer(&mut self, cx: &mut Context<Self>) {
        self.crossmatch.outer = !self.crossmatch.outer;
        cx.notify();
    }

    fn crossmatch_request(&mut self, cx: &mut Context<Self>) -> Option<Request> {
        let operands = self.operands(cx)?;
        let mut errors = Errors::default();
        let crossmatch = &self.crossmatch;
        let vizier = crossmatch.partner == Partner::Vizier;
        let wanted = if vizier {
            [Some(Operand::A), None]
        } else {
            Operand::BOTH.map(Some)
        };

        let [a, b] = wanted.map(|operand| {
            let operand = operand?;
            let Some(chosen) = &operands[operand.index()] else {
                errors.tables[operand.index()] =
                    Some(match crossmatch.choices[operand.index()].table {
                        Some(_) => text::table_closed(operand.letter()),
                        None => text::NO_TABLE_B.into(),
                    });
                return None;
            };

            let names =
                Coordinate::BOTH.map(|coordinate| match &chosen.columns[coordinate.index()] {
                    Ok(index) => Some(chosen.data.table.columns()[*index].name.clone()),
                    Err(missing) => {
                        errors.columns[operand.index()][coordinate.index()] = Some(match missing {
                            Missing::Unset => {
                                text::choose_column(coordinate.noun(), operand.letter())
                            }
                            Missing::Gone(name) => text::column_gone(operand.letter(), name),
                        });
                        None
                    }
                });
            let [Some(lon), Some(lat)] = names else {
                return None;
            };

            Some(Input {
                data: chosen.data.clone(),
                lon,
                lat,
            })
        });

        let crossmatch = &self.crossmatch;
        let radius = parse_radius(crossmatch.radius.read(cx).text());
        let prefix = crossmatch.prefix.read(cx).text().trim().to_string();
        let catalogue = crossmatch.catalogue.read(cx).text().trim().to_string();
        let pairs = crossmatch.mode != Mode::Unmatched;

        match radius {
            None => errors.radius = Some(text::BAD_RADIUS.into()),
            Some(radius) if vizier && !(radius > 0.0 && radius <= XMATCH_RADIUS_MAX) => {
                errors.radius = Some(text::service_radius(XMATCH_RADIUS_MAX));
            }
            Some(_) => {}
        }
        if pairs && prefix.is_empty() {
            errors.prefix = Some(text::NO_PREFIX.into());
        }
        if vizier && catalogue.is_empty() {
            errors.catalogue = Some(text::NO_CATALOGUE.into());
        }

        let invalid =
            errors.radius.is_some() || errors.prefix.is_some() || errors.catalogue.is_some();
        self.crossmatch.errors = errors;
        self.crossmatch.show_input_errors(cx);

        let crossmatch = &self.crossmatch;
        let b = if vizier {
            Against::Vizier {
                service: crossmatch.service.clone(),
                mirrors: crossmatch.mirrors.clone(),
                catalogue,
            }
        } else {
            Against::Table(b?)
        };
        let a = a?;
        if invalid {
            return None;
        }

        Some(Request {
            a,
            b,
            radius: radius?,
            mode: crossmatch.mode,
            prefix,
            outer: pairs && crossmatch.outer,
            name: format!("cruce-{}", crossmatch.runs + 1),
        })
    }

    pub(super) fn run_crossmatch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.crossmatch.running.is_some() {
            return;
        }

        self.crossmatch.outcome = None;
        cx.notify();

        let Some(request) = self.crossmatch_request(cx) else {
            return;
        };

        let crossmatch = &mut self.crossmatch;
        crossmatch.runs += 1;
        let id = crossmatch.runs;
        let cancels = Cancels::default();
        crossmatch.running = Some(Running {
            id,
            cancels: cancels.clone(),
        });

        let mode = request.mode;
        let job = cx.background_spawn(async move { job::run(request, &cancels) });

        cx.spawn_in(window, async move |this, cx| {
            let joined = job.await;

            this.update_in(cx, |this, window, cx| {
                this.finish_crossmatch(id, mode, joined, window, cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn cancel_crossmatch(&mut self, cx: &mut Context<Self>) {
        let Some(running) = self.crossmatch.running.take() else {
            return;
        };

        running.cancels.cancel();
        self.crossmatch.outcome = Some(Outcome::Cancelled);
        cx.notify();
    }

    fn finish_crossmatch(
        &mut self,
        id: u64,
        mode: Mode,
        joined: Result<Joined, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .crossmatch
            .running
            .as_ref()
            .is_none_or(|running| running.id != id)
        {
            return;
        }
        self.crossmatch.running = None;

        let outcome = match joined {
            Ok(Joined {
                loaded,
                matches,
                mirror,
            }) => {
                let name = loaded.dataset.name.clone();
                let rows = loaded.dataset.table.rows();
                let retired = self.retired.clone();
                let doc = cx.new(|_| Document::new(loaded, retired));
                self.add(doc, window, cx);

                Some(Outcome::Opened {
                    name,
                    rows,
                    mode,
                    matches,
                    mirror,
                })
            }
            Err(
                Failure::Match(Error::Cancelled)
                | Failure::Service(skytable_archive::Error::Cancelled)
                | Failure::Mirror(skytable_archive::Error::Cancelled),
            ) => Some(Outcome::Cancelled),
            Err(Failure::Match(error @ Error::Radius(_))) => {
                self.crossmatch.errors.radius = Some(text::crossmatch_error(&error));
                None
            }
            Err(Failure::Match(error @ Error::Duplicate(_))) => {
                self.crossmatch.errors.prefix = Some(text::crossmatch_error(&error));
                None
            }
            Err(Failure::Match(error)) => Some(Outcome::Failed(text::crossmatch_error(&error))),
            Err(Failure::Service(error)) => Some(Outcome::Failed(text::xmatch_error(&error))),
            Err(Failure::Answer) => Some(Outcome::Failed(text::XMATCH_ANSWER.into())),
            Err(Failure::Mirror(error)) => Some(Outcome::Failed(text::mirror_error(&error))),
            Err(Failure::Wide(radius)) => Some(Outcome::Failed(text::mirror_wide(
                radius,
                mirror::REGION_MAX,
            ))),
            Err(Failure::Crowded) => Some(Outcome::Failed(text::mirror_crowded(mirror::ROW_MAX))),
        };

        self.crossmatch.show_input_errors(cx);
        self.crossmatch.outcome = outcome;
        cx.notify();
    }
}

fn column(
    table: &Table,
    coordinate: Coordinate,
    chosen: &Option<String>,
) -> Result<usize, Missing> {
    match chosen {
        Some(name) => table
            .position(name)
            .ok_or_else(|| Missing::Gone(name.clone())),
        None => sky(table)
            .map(|(lon, lat)| match coordinate {
                Coordinate::Lon => lon,
                Coordinate::Lat => lat,
            })
            .ok_or(Missing::Unset),
    }
}

fn parse_radius(typed: &str) -> Option<f64> {
    typed.trim().replace(',', ".").parse().ok()
}
