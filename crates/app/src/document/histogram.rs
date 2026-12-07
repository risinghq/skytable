use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context};
use skytable_core::plot::{Gaussian, Histogram, Scale};
use skytable_core::select::Selection;

use super::{Document, Layer, Values};
use crate::theme::Ink;
use crate::timing;

pub const BINS: [usize; 10] = [10, 20, 30, 50, 75, 100, 150, 200, 300, 500];
const DEFAULT_BINS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinsKey {
    pub values: u64,
    pub span: Scale,
    pub bins: usize,
    pub generation: u64,
}

pub struct Binned {
    pub key: BinsKey,
    pub histogram: Histogram,
    pub fit: Option<Gaussian>,
    pub layers: Arc<Vec<Layer>>,
}

pub struct HistogramPlot {
    pub column: usize,
    pub defaults: usize,
    pub values: Option<Arc<Values>>,
    pub bins: usize,
    pub log: bool,
    pub normal: bool,
    pub fit: bool,
    pub view: Scale,
    pub binned: Option<Binned>,
    pub range: Option<(f64, f64)>,
    pending: bool,
    request: u64,
}

impl HistogramPlot {
    pub fn new(values: Values) -> Self {
        Self {
            column: values.column,
            defaults: values.column,
            view: values.central,
            values: Some(Arc::new(values)),
            bins: DEFAULT_BINS,
            log: false,
            normal: false,
            fit: false,
            binned: None,
            range: None,
            pending: false,
            request: 0,
        }
    }

    pub fn full(&self) -> Option<Scale> {
        self.values.as_ref().map(|values| values.full)
    }

    pub fn current(&self) -> Option<&Binned> {
        let values = self.values.as_ref()?;

        self.binned
            .as_ref()
            .filter(|binned| binned.key.values == values.id)
    }
}

impl Document {
    pub fn set_histogram_column(&mut self, column: usize, cx: &mut Context<Self>) {
        let revision = self.revision;
        let Some(state) = self.histogram.as_mut() else {
            return;
        };

        state.column = column;
        state.range = None;
        state.request += 1;
        cx.notify();

        if let Some(values) = state
            .values
            .as_ref()
            .filter(|values| values.shows(column, revision))
        {
            state.view = values.central;
            return;
        }

        self.build_values(false, cx);
    }

    pub(super) fn build_values(&mut self, keep_view: bool, cx: &mut Context<Self>) {
        let source = self.source();
        let Some(state) = self.histogram.as_mut() else {
            return;
        };

        state.request += 1;
        let request = state.request;
        let column = state.column;
        let job = cx.background_spawn(async move { Values::new(&source, column) });

        cx.spawn(async move |this, cx| {
            let values = job.await;

            this.update(cx, |this, cx| {
                let Some(state) = this.histogram.as_mut() else {
                    return;
                };
                if state.request != request {
                    return;
                }

                let same = state
                    .values
                    .as_ref()
                    .is_some_and(|old| old.full == values.full);
                if !(keep_view && same) {
                    state.view = values.central;
                }

                state.values = Some(Arc::new(values));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn step_bins(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(state) = self.histogram.as_mut() else {
            return;
        };

        let at = BINS
            .iter()
            .position(|&bins| bins >= state.bins)
            .unwrap_or(0);
        let next = at.saturating_add_signed(step).min(BINS.len() - 1);

        state.bins = BINS[next];
        cx.notify();
    }

    pub fn set_log(&mut self, log: bool, cx: &mut Context<Self>) {
        if let Some(state) = self.histogram.as_mut() {
            state.log = log;
            cx.notify();
        }
    }

    pub fn restore_histogram(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.histogram.as_mut() else {
            return;
        };

        state.bins = DEFAULT_BINS;
        state.log = false;
        state.normal = false;
        state.fit = false;

        let defaults = state.defaults;
        self.set_histogram_column(defaults, cx);
    }

    pub fn want_bins(&mut self, cx: &mut Context<Self>) {
        let generation = self.generation;
        let layers = self.layers.clone();
        let Some(state) = self.histogram.as_mut() else {
            return;
        };
        let Some(values) = state.values.clone() else {
            return;
        };

        let key = BinsKey {
            values: values.id,
            span: state.view,
            bins: state.bins,
            generation,
        };
        let current = state
            .binned
            .as_ref()
            .is_some_and(|binned| binned.key == key);
        if state.pending || current {
            return;
        }

        state.pending = true;

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let selections: Vec<&Selection> =
                layers.iter().map(|layer| &*layer.rows).collect();
            let histogram = Histogram::new(
                &values.values,
                key.span.start,
                key.span.end,
                key.bins,
                &selections,
            );
            let fit = histogram.gaussian(fitted_counts(&histogram, &layers));

            timing::report(format_args!(
                "histogram of {} rows in {} bins, {} layers, with its fit, on a background thread: {:.1} ms",
                values.values.len(),
                key.bins,
                layers.len(),
                timing::ms(start.elapsed()),
            ));
            Binned {
                key,
                histogram,
                fit,
                layers,
            }
        });

        cx.spawn(async move |this, cx| {
            let binned = job.await;

            this.update(cx, |this, cx| {
                let Some(state) = this.histogram.as_mut() else {
                    return;
                };

                state.pending = false;
                state.binned = Some(binned);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

pub fn fitted_counts<'a>(histogram: &'a Histogram, layers: &[Layer]) -> &'a [u32] {
    layers
        .iter()
        .position(|layer| layer.ink == Ink::Selection)
        .map_or_else(|| histogram.all(), |layer| histogram.selected(layer))
}
