use std::sync::Arc;

use gpui::{AppContext, Context};
use skytable_core::plot::{Axes, Axis, Projection, View};

use super::raster::{self, Raster, RasterKey};
use super::series::applied;
use super::{Document, Fraction, Series, Which};

pub struct Plot {
    pub axes: Axes,
    pub defaults: Axes,
    pub projection: Projection,
    pub series: Option<Arc<Series>>,
    pub view: View,
    pub raster: Option<Raster>,
    pub lasso: Vec<Fraction>,
    pending: bool,
    request: u64,
}

impl Plot {
    pub fn new(axes: Axes, series: Series) -> Self {
        Self {
            axes,
            defaults: axes,
            projection: Projection::Plane,
            view: series.central(axes),
            series: Some(Arc::new(series)),
            raster: None,
            lasso: Vec::new(),
            pending: false,
            request: 0,
        }
    }

    pub fn full(&self) -> Option<View> {
        self.series.as_ref().map(|series| series.full(self.axes))
    }
}

impl Document {
    pub fn set_column(&mut self, plot: usize, which: Which, column: usize, cx: &mut Context<Self>) {
        let Some(state) = self.plots.get(plot) else {
            return;
        };

        let table = &self.data.table;
        let mut axes = state.axes;
        match which {
            Which::X if axes.x.column != column => axes.x = Axis::horizontal(table, column),
            Which::Y if axes.y.column != column => axes.y = Axis::vertical(table, column),
            Which::X | Which::Y => {}
        }

        self.set_axes(plot, axes, cx);
    }

    /// Projects a sky plot onto the plane or an all-sky ellipse. A plot whose axes are not a
    /// longitude and latitude pair keeps the choice for when they are.
    pub fn set_projection(&mut self, plot: usize, projection: Projection, cx: &mut Context<Self>) {
        let Some(state) = self.plots.get_mut(plot) else {
            return;
        };
        if state.projection == projection {
            return;
        }

        state.projection = projection;
        state.lasso.clear();
        cx.notify();

        self.build_series(plot, false, cx);
    }

    pub fn restore_axes(&mut self, plot: usize, cx: &mut Context<Self>) {
        if let Some(defaults) = self.plots.get(plot).map(|state| state.defaults) {
            self.set_axes(plot, defaults, cx);
        }
    }

    fn set_axes(&mut self, plot: usize, axes: Axes, cx: &mut Context<Self>) {
        let revision = self.revision;
        let table = &self.data.table;
        let Some(state) = self.plots.get_mut(plot) else {
            return;
        };

        let projection = applied(table, axes, state.projection);
        let current = applied(table, state.axes, state.projection);
        let drawn = state
            .series
            .clone()
            .filter(|series| series.draws(axes, projection, revision));
        let building = state
            .series
            .as_ref()
            .is_some_and(|series| !series.draws(state.axes, current, revision))
            && state.axes.columns() == axes.columns();
        state.axes = axes;
        state.lasso.clear();
        cx.notify();

        if let Some(series) = drawn {
            state.request += 1;
            state.view = series.central(axes);
            return;
        }
        if building {
            return;
        }

        self.build_series(plot, false, cx);
    }

    pub(super) fn build_series(&mut self, plot: usize, keep_view: bool, cx: &mut Context<Self>) {
        let source = self.source();
        let state = &mut self.plots[plot];

        state.request += 1;
        let request = state.request;
        let (axes, projection) = (state.axes, state.projection);
        let job = cx.background_spawn(async move { Series::new(&source, axes, projection) });

        cx.spawn(async move |this, cx| {
            let series = job.await;

            this.update(cx, |this, cx| {
                let state = &mut this.plots[plot];
                if state.request != request {
                    return;
                }

                let full = series.full(state.axes);
                let same = state
                    .series
                    .as_ref()
                    .is_some_and(|old| old.full(state.axes) == full);
                if !(keep_view && same) {
                    state.view = series.central(state.axes);
                }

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

    pub fn want_raster(
        &mut self,
        plot: usize,
        size: (u32, u32),
        dot: usize,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let layers = self.layers.clone();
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
            dot,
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

        let job = cx.background_spawn(async move { raster::build(&series, binned, key, &layers) });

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
