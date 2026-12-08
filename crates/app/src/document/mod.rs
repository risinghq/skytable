mod calculated;
mod dataset;
mod export;
mod filter;
mod gesture;
mod histogram;
mod plots;
mod raster;
mod scope;
mod selections;
mod series;
mod summary;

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
pub use histogram::{BINS, HistogramPlot, fitted_counts};
pub use plots::Plot;
pub use raster::shade_layers;
pub use scope::{Calculated, Dependent, Problem};
pub use selections::{Combine, Layer, Saved};
#[cfg(test)]
pub use series::Arrows;
pub use series::{Depth, Series, Shape, Source, Values, orbit};

use crate::timing;
use summary::Summaries;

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
    pub layers: Arc<Vec<Layer>>,
    pub saved: Vec<Saved>,
    pub sort: Option<(usize, Direction)>,
    pub only_selected: bool,
    pub scope: Option<Arc<Selection>>,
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
    scoped: Arc<Selection>,
    operands: [Option<usize>; 2],
    summaries: Summaries,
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
            layers: Arc::default(),
            saved: Vec::new(),
            sort: None,
            only_selected: false,
            scope: None,
            position: Position::default(),
            plots,
            histogram,
            calculated: Vec::new(),
            deriving: false,
            filter: Filter::default(),
            export: Export::default(),
            revision: 0,
            picked: Arc::default(),
            scoped: Arc::default(),
            operands: [None; 2],
            summaries: Summaries::default(),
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

    pub fn shown(&self) -> Option<&Arc<Selection>> {
        if self.only_selected {
            self.scope.as_ref()
        } else {
            self.filter.shown()
        }
    }

    pub fn source(&self) -> Source {
        Source {
            data: self.data.clone(),
            rows: self.shown().cloned(),
            revision: self.revision,
        }
    }

    pub fn shown_stats(&self, column: usize) -> Option<&Stats> {
        if self.only_selected {
            let scope = self.scope.as_ref()?;
            return self.stats_of(scope)?.get(column);
        }

        self.filter
            .shown()
            .and(self.filter.stats.as_ref())
            .and_then(|stats| stats.get(column))
            .or(self.data.stats.get(column))
    }

    pub fn selection_is_scope(&self) -> bool {
        self.only_selected
            && self
                .scope
                .as_ref()
                .is_some_and(|scope| Arc::ptr_eq(scope, &self.selection))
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
        let scoping = self.only_selected;

        if selection.is_empty() {
            self.only_selected = false;
        } else if scoping {
            self.scoped = selection.clone();
        }
        self.picked = selection;

        if scoping {
            self.apply_scope(cx);
            self.rescope(cx);
        } else {
            self.apply_selection(cx);
        }
    }

    fn apply_selection(&mut self, cx: &mut Context<Self>) {
        self.selection = self.under_filter(&self.picked);
        self.relayer(cx);
    }

    fn apply_scope(&mut self, cx: &mut Context<Self>) {
        self.selection = self.under_filter(&self.picked);
        self.scope = if !self.only_selected {
            None
        } else if Arc::ptr_eq(&self.scoped, &self.picked) {
            Some(self.selection.clone())
        } else {
            Some(self.under_filter(&self.scoped))
        };

        self.relayer(cx);
    }

    fn rescope(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        self.refresh(cx);
        self.relist(cx);
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.select_request += 1;
        self.position.cursor = None;
        self.position.anchor = None;

        if !self.picked.is_empty() || self.only_selected {
            self.set_selection(Arc::default(), cx);
        }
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
        if only == self.only_selected || (only && self.selection.is_empty()) {
            return;
        }

        self.only_selected = only;
        self.scoped = self.picked.clone();
        self.apply_scope(cx);
        self.rescope(cx);
    }

    fn relist(&mut self, cx: &mut Context<Self>) {
        self.rows_request += 1;
        let request = self.rows_request;
        let total = self.total();
        let order = self.order.clone();

        let Some(only) = self.shown().cloned() else {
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
        self.picked = Arc::new(selection);
        self.apply_selection(cx);
    }

    pub fn scroll_to(&mut self, top: f64, left: f32, cx: &mut Context<Self>) {
        self.position.top = top;
        self.position.left = left;
        cx.notify();
    }
}
