use gpui::Context;
use skytable_core::plot::{Scale, View};

use crate::document::{Document, Fraction, HistogramPlot, Pane, Plot, Which};

impl Plot {
    pub fn central(&self) -> Option<View> {
        self.series.as_ref().map(|series| series.central(self.axes))
    }
}

impl HistogramPlot {
    pub fn central(&self) -> Option<Scale> {
        self.values.as_ref().map(|values| values.central)
    }
}

impl Document {
    pub fn zoom_to(&mut self, pane: Pane, from: Fraction, to: Fraction, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                state.view.x = state.view.x.between(from.0, to.0);
                state.view.y = state.view.y.between(from.1, to.1);
            }
            Pane::Histogram => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                state.view = state.view.between(from.0, to.0);
            }
        }

        cx.notify();
    }

    pub fn set_range(
        &mut self,
        pane: Pane,
        which: Which,
        (low, high): (f64, f64),
        cx: &mut Context<Self>,
    ) {
        match (pane, which) {
            (Pane::Plot(plot), _) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                let scale = match which {
                    Which::X => &mut state.view.x,
                    Which::Y => &mut state.view.y,
                };
                *scale = scale.bounded_by(low, high);
            }
            (Pane::Histogram, Which::X) => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                state.view = state.view.bounded_by(low, high);
            }
            (Pane::Histogram, Which::Y) => return,
        }

        cx.notify();
    }

    pub fn autoscale(&mut self, pane: Pane, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                let Some(central) = state.central() else {
                    return;
                };
                state.view = central;
            }
            Pane::Histogram => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                let Some(central) = state.central() else {
                    return;
                };
                state.view = central;
            }
        }

        cx.notify();
    }

    pub fn set_normal(&mut self, normal: bool, cx: &mut Context<Self>) {
        if let Some(state) = self.histogram.as_mut() {
            state.normal = normal;
            cx.notify();
        }
    }

    pub fn set_fit(&mut self, fit: bool, cx: &mut Context<Self>) {
        if let Some(state) = self.histogram.as_mut() {
            state.fit = fit;
            cx.notify();
        }
    }
}
