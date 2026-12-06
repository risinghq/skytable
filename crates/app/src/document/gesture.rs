use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context};
use skytable_core::select::{Interval, Lasso, Selection};

use super::{Document, Fraction};
use crate::timing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Plot(usize),
    Histogram,
}

pub enum Stroke {
    Begin(Fraction),
    Extend(Fraction),
    End,
}

#[derive(Clone, Copy)]
enum Gesture {
    Lasso,
    Range,
}

impl Gesture {
    fn name(self) -> &'static str {
        match self {
            Gesture::Lasso => "lasso",
            Gesture::Range => "range",
        }
    }

    fn arrived(self) -> &'static str {
        match self {
            Gesture::Lasso => "frame after the lasso selection arrives",
            Gesture::Range => "frame after the range selection arrives",
        }
    }
}

impl Document {
    pub fn stroke(&mut self, pane: Pane, stroke: Stroke, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => self.lasso(plot, stroke, cx),
            Pane::Histogram => self.range(stroke, cx),
        }
    }

    fn lasso(&mut self, plot: usize, stroke: Stroke, cx: &mut Context<Self>) {
        let Some(drawing) = self.plots.get(plot).map(|p| !p.lasso.is_empty()) else {
            return;
        };

        match stroke {
            Stroke::Begin(at) => {
                self.clear_strokes();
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

    fn range(&mut self, stroke: Stroke, cx: &mut Context<Self>) {
        if self.histogram.is_none() {
            return;
        }

        match stroke {
            Stroke::Begin((fx, _)) => {
                self.clear_strokes();
                if let Some(state) = self.histogram.as_mut() {
                    state.range = Some((fx, fx));
                }
            }

            Stroke::Extend((fx, _)) => {
                let Some(range) = self
                    .histogram
                    .as_mut()
                    .and_then(|state| state.range.as_mut())
                else {
                    return;
                };

                range.1 = fx;
            }

            Stroke::End => {
                let Some(range) = self.histogram.as_mut().and_then(|state| state.range.take())
                else {
                    return;
                };

                self.select_between(range, cx);
            }
        }

        cx.notify();
    }

    fn clear_strokes(&mut self) {
        for plot in &mut self.plots {
            plot.lasso.clear();
        }

        if let Some(state) = self.histogram.as_mut() {
            state.range = None;
        }
    }

    fn select_inside(&mut self, plot: usize, lasso: &[Fraction], cx: &mut Context<Self>) {
        let state = &self.plots[plot];
        let Some(series) = state.series.clone() else {
            return;
        };

        let view = state.view;
        let vertices: Vec<(f64, f64)> = lasso
            .iter()
            .map(|&(fx, fy)| (view.x.value(fx), view.y.value(fy)))
            .collect();
        let rows = series.x.values.len();

        let describe = format!("lasso of {} vertices over {rows} rows", vertices.len());
        self.select_with(Gesture::Lasso, describe, cx, move || {
            Lasso::new(vertices)
                .map(|lasso| lasso.select(&series.x.values, &series.y.values))
                .unwrap_or_default()
        });
    }

    fn select_between(&mut self, (from, to): (f64, f64), cx: &mut Context<Self>) {
        let Some(state) = self.histogram.as_ref() else {
            return;
        };
        let Some(values) = state.values.clone() else {
            return;
        };

        let interval = Interval::new(state.view.value(from), state.view.value(to));
        let rows = values.values.len();

        let describe = format!("range over {rows} rows");
        self.select_with(Gesture::Range, describe, cx, move || {
            interval
                .map(|interval| interval.select(&values.values))
                .unwrap_or_default()
        });
    }

    fn select_with(
        &mut self,
        gesture: Gesture,
        describe: String,
        cx: &mut Context<Self>,
        select: impl FnOnce() -> Selection + Send + 'static,
    ) {
        let released = Instant::now();
        let rows = (!self.only_selected).then(|| self.rows.clone());

        self.select_request += 1;
        let request = self.select_request;

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let selection = select();
            let first = rows.and_then(|rows| rows.first_selected(&selection));

            timing::report(format_args!(
                "{describe}, on a background thread: {:.1} ms",
                timing::ms(start.elapsed()),
            ));
            (selection, first)
        });

        cx.spawn(async move |this, cx| {
            let (selection, first) = job.await;

            this.update(cx, |this, cx| {
                if this.select_request != request {
                    return;
                }

                if let Some(first) = first {
                    this.position.top = first as f64;
                }
                this.position.cursor = None;
                this.position.anchor = None;

                timing::start(gesture.arrived());
                this.set_selection(Arc::new(selection), cx);
            })
            .ok();
        })
        .detach();

        timing::report(format_args!(
            "{} release on the UI thread: {:.2} ms",
            gesture.name(),
            timing::ms(released.elapsed()),
        ));
    }

    pub fn zoom(&mut self, pane: Pane, anchor: Fraction, factor: f64, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                state.view = state.view.zoomed(anchor, factor);
            }
            Pane::Histogram => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                state.view = state.view.zoomed(anchor.0, factor);
            }
        }

        cx.notify();
    }

    pub fn pan(&mut self, pane: Pane, by: Fraction, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                state.view = state.view.panned(by);
            }
            Pane::Histogram => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                state.view = state.view.panned(by.0);
            }
        }

        cx.notify();
    }

    pub fn reset_view(&mut self, pane: Pane, cx: &mut Context<Self>) {
        match pane {
            Pane::Plot(plot) => {
                let Some(state) = self.plots.get_mut(plot) else {
                    return;
                };
                let Some(full) = state.full() else {
                    return;
                };
                state.view = full;
            }
            Pane::Histogram => {
                let Some(state) = self.histogram.as_mut() else {
                    return;
                };
                let Some(full) = state.full() else {
                    return;
                };
                state.view = full;
            }
        }

        cx.notify();
    }
}
