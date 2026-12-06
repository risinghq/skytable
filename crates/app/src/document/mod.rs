mod calculated;
mod dataset;
mod export;
mod filter;
mod gesture;
mod histogram;
mod plots;
mod raster;
mod scope;
mod series;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context, RenderImage};
use skytable_core::select::Selection;
use skytable_core::table::{Direction, Stats, sort, visible};

pub use dataset::{Dataset, Loaded, load};
pub use export::{Export, Format, Outcome, Subset};
pub use filter::Filter;
pub use gesture::{Pane, Stroke};
pub use histogram::{BINS, HistogramPlot};
pub use plots::Plot;
pub use scope::{Calculated, Dependent, Problem};
pub use series::{Series, Source, Values};

use crate::{text, timing};

pub type Fraction = (f64, f64);

pub type Retired = Rc<RefCell<Vec<Arc<RenderImage>>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Only,
    Toggle,
    Extend,
}

#[derive(Clone)]
pub enum Rows {
    All(usize),
    Listed(Arc<Vec<u32>>),
}

impl Rows {
    pub fn len(&self) -> usize {
        match self {
            Rows::All(count) => *count,
            Rows::Listed(rows) => rows.len(),
        }
    }

    pub fn get(&self, index: usize) -> Option<usize> {
        match self {
            Rows::All(count) => (index < *count).then_some(index),
            Rows::Listed(rows) => rows.get(index).map(|&row| row as usize),
        }
    }

    fn first_selected(&self, selection: &Selection) -> Option<usize> {
        match self {
            Rows::All(_) => selection.rows().next(),
            Rows::Listed(rows) => rows
                .iter()
                .position(|&row| selection.contains(row as usize)),
        }
    }
}

pub struct Saved {
    pub name: String,
    pub selection: Arc<Selection>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Position {
    pub top: f64,
    pub left: f32,
    pub cursor: Option<usize>,
    anchor: Option<usize>,
}

pub struct Document {
    pub data: Arc<Dataset>,
    pub selection: Arc<Selection>,
    pub generation: u64,
    pub selected_stats: Option<Arc<Vec<Stats>>>,
    pub saved: Vec<Saved>,
    pub sort: Option<(usize, Direction)>,
    pub only_selected: bool,
    pub rows: Rows,
    pub position: Position,
    pub plots: Vec<Plot>,
    pub histogram: Option<HistogramPlot>,
    pub calculated: Vec<Calculated>,
    pub deriving: bool,
    pub filter: Filter,
    pub export: Export,
    revision: u64,
    picked: Arc<Selection>,
    order: Option<Arc<Vec<u32>>>,
    retired: Retired,
    select_request: u64,
    order_request: u64,
    rows_request: u64,
}

impl Document {
    pub fn new(loaded: Loaded, retired: Retired) -> Self {
        let Loaded {
            dataset,
            plots,
            histogram,
        } = loaded;

        let plots = plots
            .into_iter()
            .flatten()
            .map(|(axes, series)| Plot::new(axes, series))
            .collect();
        let histogram = histogram.map(HistogramPlot::new);

        Self {
            rows: Rows::All(dataset.table.rows()),
            data: dataset,
            selection: Arc::default(),
            generation: 0,
            selected_stats: None,
            saved: Vec::new(),
            sort: None,
            only_selected: false,
            position: Position::default(),
            plots,
            histogram,
            calculated: Vec::new(),
            deriving: false,
            filter: Filter::default(),
            export: Export::default(),
            revision: 0,
            picked: Arc::default(),
            order: None,
            retired,
            select_request: 0,
            order_request: 0,
            rows_request: 0,
        }
    }

    pub fn total(&self) -> usize {
        self.data.table.rows()
    }

    pub fn source(&self) -> Source {
        Source {
            data: self.data.clone(),
            filter: self.filter.shown().cloned(),
            revision: self.revision,
        }
    }

    pub fn shown_stats(&self, column: usize) -> &Stats {
        self.filter
            .shown()
            .and(self.filter.stats.as_ref())
            .and_then(|stats| stats.get(column))
            .unwrap_or(&self.data.stats[column])
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        for plot in 0..self.plots.len() {
            self.build_series(plot, true, cx);
        }

        self.build_values(true, cx);
    }

    pub fn release(&mut self) {
        let mut retired = self.retired.borrow_mut();

        for plot in &mut self.plots {
            retired.extend(plot.raster.take().map(|raster| raster.image));
        }
    }

    pub fn set_selection(&mut self, selection: Arc<Selection>, cx: &mut Context<Self>) {
        self.select(selection, cx);

        if self.only_selected {
            self.relist(cx);
        }
    }

    fn select(&mut self, picked: Arc<Selection>, cx: &mut Context<Self>) {
        self.picked = picked;
        self.apply_selection(cx);
    }

    fn apply_selection(&mut self, cx: &mut Context<Self>) {
        self.selection = match self.filter.shown() {
            Some(passed) if !self.picked.is_empty() => Arc::new(self.picked.intersection(passed)),
            _ => self.picked.clone(),
        };
        self.generation += 1;
        self.selected_stats = None;

        self.summarise(cx);
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.select_request += 1;
        self.position.cursor = None;
        self.position.anchor = None;

        if !self.picked.is_empty() {
            self.set_selection(Arc::default(), cx);
        }
    }

    fn summarise(&mut self, cx: &mut Context<Self>) {
        if self.selection.is_empty() {
            return;
        }

        let generation = self.generation;
        let data = self.data.clone();
        let selection = self.selection.clone();

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let stats = data.table.stats(Some(&selection));

            timing::report(format_args!(
                "statistics of {} selected rows: {:.1} ms",
                selection.count(),
                timing::ms(start.elapsed()),
            ));
            stats
        });

        cx.spawn(async move |this, cx| {
            let stats = job.await;

            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.selected_stats = Some(Arc::new(stats));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn sort_by(&mut self, column: usize, cx: &mut Context<Self>) {
        let direction = match self.sort {
            Some((current, Direction::Ascending)) if current == column => {
                Some(Direction::Descending)
            }
            Some((current, Direction::Descending)) if current == column => None,
            _ => Some(Direction::Ascending),
        };
        self.sort = direction.map(|direction| (column, direction));
        self.order_by(cx);
    }

    fn order_by(&mut self, cx: &mut Context<Self>) {
        self.order_request += 1;

        let Some((column, direction)) = self.sort else {
            self.order = None;
            self.relist(cx);
            cx.notify();
            return;
        };

        let request = self.order_request;
        let data = self.data.clone();

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let order = sort(&data.table.columns()[column], direction);

            timing::report(format_args!(
                "sort {} rows by {}: {:.1} ms",
                data.table.rows(),
                data.table.columns()[column].name,
                timing::ms(start.elapsed()),
            ));
            Arc::new(order)
        });

        cx.spawn(async move |this, cx| {
            let order = job.await;

            this.update(cx, |this, cx| {
                if this.order_request != request {
                    return;
                }

                this.order = Some(order);
                this.relist(cx);
                timing::start("frame after sorting");
                cx.notify();
            })
            .ok();
        })
        .detach();

        cx.notify();
    }

    pub fn set_only_selected(&mut self, only: bool, cx: &mut Context<Self>) {
        self.only_selected = only;
        self.relist(cx);
        cx.notify();
    }

    fn relist(&mut self, cx: &mut Context<Self>) {
        self.rows_request += 1;
        let request = self.rows_request;
        let total = self.total();
        let order = self.order.clone();

        let only = if self.only_selected {
            Some(self.selection.clone())
        } else {
            self.filter.shown().cloned()
        };
        let Some(only) = only else {
            self.show(order.map_or(Rows::All(total), Rows::Listed));
            return;
        };

        let job = cx.background_spawn(async move {
            Arc::new(visible(
                total,
                order.as_deref().map(Vec::as_slice),
                Some(&only),
            ))
        });

        cx.spawn(async move |this, cx| {
            let rows = job.await;

            this.update(cx, |this, cx| {
                if this.rows_request == request {
                    this.show(Rows::Listed(rows));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn show(&mut self, rows: Rows) {
        self.rows = rows;
        self.position.top = 0.0;
        self.position.cursor = None;
        self.position.anchor = None;
    }

    pub fn pick(&mut self, index: usize, pick: Pick, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let total = self.total();

        let selection = match (pick, self.position.anchor) {
            (Pick::Toggle, _) => self.picked.toggled(total, row),
            (Pick::Extend, Some(anchor)) => {
                let range = anchor.min(index)..=anchor.max(index);
                Selection::from_rows(total, range.filter_map(|i| self.rows.get(i)))
            }
            _ => Selection::from_rows(total, [row]),
        };

        self.position.cursor = Some(index);
        if pick != Pick::Extend || self.position.anchor.is_none() {
            self.position.anchor = Some(index);
        }

        self.select_request += 1;
        self.select(Arc::new(selection), cx);
    }

    pub fn scroll_to(&mut self, top: f64, left: f32, cx: &mut Context<Self>) {
        self.position.top = top;
        self.position.left = left;
        cx.notify();
    }

    pub fn save(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.selection.is_empty() {
            return;
        }

        let name = match name.trim() {
            "" => text::selection_name(self.saved.len() + 1),
            name => name.to_string(),
        };

        match self.saved.iter_mut().find(|saved| saved.name == name) {
            Some(saved) => saved.selection = self.selection.clone(),
            None => self.saved.push(Saved {
                name,
                selection: self.selection.clone(),
            }),
        }

        cx.notify();
    }

    pub fn restore(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(saved) = self.saved.get(index) {
            let selection = saved.selection.clone();
            self.select_request += 1;
            self.set_selection(selection, cx);
        }
    }

    pub fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.saved.len() {
            self.saved.remove(index);
            cx.notify();
        }
    }
}
