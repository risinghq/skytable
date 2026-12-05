mod dataset;
mod raster;
mod series;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context, RenderImage};
use skytable_core::plot::{Axes, View};
use skytable_core::select::{Lasso, Selection};
use skytable_core::table::{Direction, Stats, sort, visible};

pub use dataset::{Dataset, Loaded, load};
pub use raster::{Raster, RasterKey};
pub use series::{Series, Values};

use crate::{text, timing};

pub type Fraction = (f64, f64);

pub type Retired = Rc<RefCell<Vec<Arc<RenderImage>>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    X,
    Y,
}

pub enum Stroke {
    Begin(Fraction),
    Extend(Fraction),
    End,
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

pub struct Plot {
    pub axes: Axes,
    pub defaults: Axes,
    pub series: Option<Arc<Series>>,
    pub view: View,
    pub raster: Option<Raster>,
    pub lasso: Vec<Fraction>,
    pending: bool,
    request: u64,
}

impl Plot {
    pub fn full(&self) -> Option<View> {
        self.series.as_ref().map(|series| series.full(self.axes))
    }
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
    order: Option<Arc<Vec<u32>>>,
    retired: Retired,
    lasso_request: u64,
    order_request: u64,
    rows_request: u64,
}

impl Document {
    pub fn new(loaded: Loaded, retired: Retired) -> Self {
        let Loaded { dataset, plots } = loaded;

        let plots = plots
            .into_iter()
            .flatten()
            .map(|(axes, series)| Plot {
                axes,
                defaults: axes,
                view: series.full(axes),
                series: Some(Arc::new(series)),
                raster: None,
                lasso: Vec::new(),
                pending: false,
                request: 0,
            })
            .collect();

        Self {
            rows: Rows::All(dataset.table.rows()),
            data: Arc::new(dataset),
            selection: Arc::default(),
            generation: 0,
            selected_stats: None,
            saved: Vec::new(),
            sort: None,
            only_selected: false,
            position: Position::default(),
            plots,
            order: None,
            retired,
            lasso_request: 0,
            order_request: 0,
            rows_request: 0,
        }
    }

    pub fn total(&self) -> usize {
        self.data.table.rows()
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

    fn select(&mut self, selection: Arc<Selection>, cx: &mut Context<Self>) {
        self.selection = selection;
        self.generation += 1;
        self.selected_stats = None;

        self.summarise(cx);
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.lasso_request += 1;
        self.position.cursor = None;
        self.position.anchor = None;

        if !self.selection.is_empty() {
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
        self.order_request += 1;

        let Some(direction) = direction else {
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

        if !self.only_selected {
            self.show(order.map_or(Rows::All(total), Rows::Listed));
            return;
        }

        let only = self.selection.clone();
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
            (Pick::Toggle, _) => self.selection.toggled(total, row),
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

        self.lasso_request += 1;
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
            self.lasso_request += 1;
            self.set_selection(selection, cx);
        }
    }

    pub fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.saved.len() {
            self.saved.remove(index);
            cx.notify();
        }
    }

    pub fn stroke(&mut self, plot: usize, stroke: Stroke, cx: &mut Context<Self>) {
        let Some(drawing) = self.plots.get(plot).map(|p| !p.lasso.is_empty()) else {
            return;
        };

        match stroke {
            Stroke::Begin(at) => {
                for other in &mut self.plots {
                    other.lasso.clear();
                }
                self.plots[plot].lasso.push(at);
            }

            Stroke::Extend(_) | Stroke::End if !drawing => return,

            Stroke::Extend(at) => {
                let lasso = &mut self.plots[plot].lasso;

                if lasso.last().is_some_and(|&last| last != at) {
                    lasso.push(at);
                }
            }

            Stroke::End => {
                let lasso = std::mem::take(&mut self.plots[plot].lasso);
                self.select_inside(plot, &lasso, cx);
            }
        }

        cx.notify();
    }

    fn select_inside(&mut self, plot: usize, lasso: &[Fraction], cx: &mut Context<Self>) {
        let released = Instant::now();
        let state = &self.plots[plot];
        let Some(series) = state.series.clone() else {
            return;
        };

        let view = state.view;
        let vertices: Vec<(f64, f64)> = lasso
            .iter()
            .map(|&(fx, fy)| (view.x.value(fx), view.y.value(fy)))
            .collect();
        let count = vertices.len();
        let rows = (!self.only_selected).then(|| self.rows.clone());

        self.lasso_request += 1;
        let request = self.lasso_request;

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let selection = Lasso::new(vertices)
                .map(|lasso| lasso.select(&series.x.values, &series.y.values))
                .unwrap_or_default();
            let first = rows.and_then(|rows| rows.first_selected(&selection));

            timing::report(format_args!(
                "lasso of {count} vertices over {} rows, on a background thread: {:.1} ms",
                series.x.values.len(),
                timing::ms(start.elapsed()),
            ));
            (selection, first)
        });

        cx.spawn(async move |this, cx| {
            let (selection, first) = job.await;

            this.update(cx, |this, cx| {
                if this.lasso_request != request {
                    return;
                }

                if let Some(first) = first {
                    this.position.top = first as f64;
                }
                this.position.cursor = None;
                this.position.anchor = None;

                timing::start("frame after the lasso selection arrives");
                this.set_selection(Arc::new(selection), cx);
            })
            .ok();
        })
        .detach();

        timing::report(format_args!(
            "lasso release on the UI thread: {:.2} ms",
            timing::ms(released.elapsed()),
        ));
    }

    pub fn zoom(&mut self, plot: usize, anchor: Fraction, factor: f64, cx: &mut Context<Self>) {
        if let Some(state) = self.plots.get_mut(plot) {
            state.view = state.view.zoomed(anchor, factor);
            cx.notify();
        }
    }

    pub fn pan(&mut self, plot: usize, by: Fraction, cx: &mut Context<Self>) {
        if let Some(state) = self.plots.get_mut(plot) {
            state.view = state.view.panned(by);
            cx.notify();
        }
    }

    pub fn reset_view(&mut self, plot: usize, cx: &mut Context<Self>) {
        if let Some(state) = self.plots.get_mut(plot)
            && let Some(full) = state.full()
        {
            state.view = full;
            cx.notify();
        }
    }

    pub fn set_column(&mut self, plot: usize, which: Which, column: usize, cx: &mut Context<Self>) {
        let Some(state) = self.plots.get(plot) else {
            return;
        };

        let mut axes = state.axes;
        match which {
            Which::X => axes.x.column = column,
            Which::Y => axes.y.column = column,
        }

        self.set_axes(plot, axes, cx);
    }

    pub fn restore_axes(&mut self, plot: usize, cx: &mut Context<Self>) {
        if let Some(defaults) = self.plots.get(plot).map(|state| state.defaults) {
            self.set_axes(plot, defaults, cx);
        }
    }

    fn set_axes(&mut self, plot: usize, axes: Axes, cx: &mut Context<Self>) {
        let Some(state) = self.plots.get_mut(plot) else {
            return;
        };

        let drawn = state.series.clone().filter(|series| series.draws(axes));
        let building = state
            .series
            .as_ref()
            .is_some_and(|series| !series.draws(state.axes))
            && state.axes.columns() == axes.columns();
        state.axes = axes;
        state.lasso.clear();
        cx.notify();

        if let Some(series) = drawn {
            state.request += 1;
            state.view = series.full(axes);
            return;
        }
        if building {
            return;
        }

        state.request += 1;
        let request = state.request;
        let data = self.data.clone();
        let job = cx.background_spawn(async move { Series::new(&data.table, axes) });

        cx.spawn(async move |this, cx| {
            let series = job.await;

            this.update(cx, |this, cx| {
                let state = &mut this.plots[plot];
                if state.request != request {
                    return;
                }

                state.view = series.full(state.axes);
                state.series = Some(Arc::new(series));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn invert(&mut self, plot: usize, which: Which, cx: &mut Context<Self>) {
        let Some(state) = self.plots.get_mut(plot) else {
            return;
        };

        match which {
            Which::X => {
                state.axes.x.inverted = !state.axes.x.inverted;
                state.view.x = state.view.x.reversed();
            }
            Which::Y => {
                state.axes.y.inverted = !state.axes.y.inverted;
                state.view.y = state.view.y.reversed();
            }
        }

        cx.notify();
    }

    pub fn want_raster(&mut self, plot: usize, size: (u32, u32), cx: &mut Context<Self>) {
        let generation = self.generation;
        let selection = self.selection.clone();
        let Some(state) = self.plots.get_mut(plot) else {
            return;
        };
        let Some(series) = state.series.clone() else {
            return;
        };

        let key = RasterKey {
            series: series.id,
            view: state.view,
            size,
            generation,
        };
        let current = state
            .raster
            .as_ref()
            .is_some_and(|raster| raster.key == key);
        if state.pending || current {
            return;
        }

        let binned = state
            .raster
            .as_ref()
            .and_then(|raster| raster.reusable(&key));
        state.pending = true;

        let job =
            cx.background_spawn(async move { raster::build(&series, binned, key, &selection) });

        cx.spawn(async move |this, cx| {
            let raster = job.await;

            this.update(cx, |this, cx| {
                let state = &mut this.plots[plot];
                state.pending = false;

                if let Some(old) = state.raster.replace(raster) {
                    this.retired.borrow_mut().push(old.image);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
