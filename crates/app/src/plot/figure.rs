use std::sync::Arc;

use gpui::Rgba;
use skytable_core::figure::{Axis, Bar, Body, Colour, Figure, Layout, Style, Swatch, Tick};
use skytable_core::plot::{Counts, Density, Histogram, Scale, View, shade};
use skytable_core::select::Selection;

use super::axes::{self, Ruler};
use super::heading;
use super::histogram::count_rulers;
use crate::document::{Document, Pane, Series, Values};
use crate::{text, theme};

pub struct Sketch {
    title: String,
    selection: Arc<Selection>,
    kind: Kind,
}

enum Kind {
    Scatter {
        series: Arc<Series>,
        view: View,
    },
    Histogram {
        values: Arc<Values>,
        view: Scale,
        bins: usize,
        log: bool,
    },
}

impl Sketch {
    pub fn new(document: &Document, pane: Pane) -> Option<Self> {
        let title = heading(document, pane)?.title;
        let selection = document.selection.clone();

        let kind = match pane {
            Pane::Plot(index) => {
                let plot = document.plots.get(index)?;

                Kind::Scatter {
                    series: plot.series.clone()?,
                    view: plot.view,
                }
            }
            Pane::Histogram => {
                let state = document.histogram.as_ref()?;

                Kind::Histogram {
                    values: state.values.clone()?,
                    view: state.view,
                    bins: state.bins,
                    log: state.log,
                }
            }
        };

        Some(Self {
            title,
            selection,
            kind,
        })
    }

    pub fn draw(self) -> Figure {
        let layout = Layout::EXPORT;
        let area = layout.area();
        let x_target = axes::x_target(area.width);
        let y_target = axes::y_target(area.height);

        let mut figure = Figure {
            layout,
            title: self.title,
            x: Axis {
                title: String::new(),
                ticks: Vec::new(),
            },
            y: Axis {
                title: String::new(),
                ticks: Vec::new(),
            },
            body: Body::Bars(Vec::new()),
            legend: Vec::new(),
            caption: Vec::new(),
            style: style(),
        };

        match self.kind {
            Kind::Scatter { series, view } => {
                let (width, height) = layout.pixels();
                let density = Density::new(
                    &series.x.values,
                    &series.y.values,
                    view,
                    width as usize,
                    height as usize,
                );
                let selected = density.selected(&self.selection);

                figure.body = Body::Density(shade(
                    density.all(),
                    &selected,
                    &theme::density(),
                    &theme::highlight(),
                ));
                figure.x = axis(&series.x.label, axes::rulers(view.x, x_target, &series.x));
                figure.y = axis(&series.y.label, axes::rulers(view.y, y_target, &series.y));
            }
            Kind::Histogram {
                values,
                view,
                bins,
                log,
            } => {
                let histogram =
                    Histogram::new(&values.values, view.start, view.end, bins, &self.selection);
                let counts = Counts::new(histogram.tallest(), log);
                let selecting = !self.selection.is_empty();

                let (all, selected) = if selecting {
                    (theme::neutral(8), Some(theme::accent()))
                } else {
                    (theme::neutral(11), None)
                };
                let mut drawn = bars(view, &histogram, counts, histogram.all(), all);
                if let Some(colour) = selected {
                    drawn.extend(bars(view, &histogram, counts, histogram.selected(), colour));
                }

                figure.body = Body::Bars(drawn);
                figure.x = axis(&values.label, axes::rulers(view, x_target, &values));
                figure.y = axis(
                    if selecting { "" } else { text::COUNT_AXIS },
                    count_rulers(counts, y_target),
                );

                if selecting {
                    figure.legend = vec![
                        swatch(theme::neutral(8), text::ALL_ROWS),
                        swatch(theme::accent(), text::SELECTED_ROWS),
                    ];
                }
                figure.caption = text::missing_rows(
                    histogram.missing().saturating_sub(values.hidden),
                    selecting.then(|| histogram.missing_selected()),
                );
            }
        }

        figure
    }
}

fn axis(title: &str, rulers: Vec<Ruler>) -> Axis {
    Axis {
        title: title.into(),
        ticks: rulers
            .into_iter()
            .map(|ruler| Tick {
                fraction: ruler.fraction,
                label: ruler.label,
            })
            .collect(),
    }
}

fn bars(
    view: Scale,
    histogram: &Histogram,
    counts: Counts,
    heights: &[u32],
    colour: Rgba,
) -> Vec<Bar> {
    heights
        .iter()
        .enumerate()
        .filter(|&(_, &count)| count > 0)
        .map(|(bin, &count)| Bar {
            from: view.fraction(histogram.edge(bin)),
            to: view.fraction(histogram.edge(bin + 1)),
            height: counts.height(f64::from(count)),
            colour: bytes(colour),
        })
        .collect()
}

fn swatch(colour: Rgba, label: &str) -> Swatch {
    Swatch {
        colour: bytes(colour),
        label: label.into(),
    }
}

fn style() -> Style {
    Style {
        small: f32::from(theme::TEXT_SMALL),
        body: f32::from(theme::TEXT_BODY),
        background: bytes(theme::neutral(1)),
        rule: bytes(theme::neutral(4)),
        frame: bytes(theme::neutral(6)),
        tick: bytes(theme::neutral(8)),
        muted: bytes(theme::neutral(11)),
        ink: bytes(theme::neutral(12)),
    }
}

fn bytes(colour: Rgba) -> Colour {
    [colour.r, colour.g, colour.b, colour.a].map(|channel| (channel * 255.0).round() as u8)
}
