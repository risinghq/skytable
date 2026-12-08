use std::sync::Arc;

use gpui::Rgba;
use skytable_core::figure::{
    Axis, Bar, Body, Colour, Figure, Layout, Line, Note, Style, Swatch, Tick,
};
use skytable_core::plot::{Density, Histogram, Scale, View};
use skytable_core::select::Selection;

use super::axes::{self, Ruler};
use super::histogram::{self, CURVE_WIDTH, OUTLINE_WIDTH, Options, Shape};
use super::{arrows, dot, graticule, heading};
use crate::document::{Document, Layer, Pane, Series, Values, fitted_counts, shade_layers};
use crate::{text, theme};

const GUIDE_WIDTH: f32 = 1.0;

pub struct Sketch {
    pub(super) title: String,
    pub(super) layers: Arc<Vec<Layer>>,
    /// The three axes of a 3-D plot. A turned cube has no fixed horizontal or vertical column.
    pub(super) cube: Option<String>,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    Scatter {
        series: Arc<Series>,
        view: View,
    },
    Histogram {
        values: Arc<Values>,
        view: Scale,
        bins: usize,
        options: Options,
    },
}

impl Sketch {
    pub fn new(document: &Document, pane: Pane) -> Option<Self> {
        let title = heading(document, pane)?.title;
        let layers = document.layers.clone();
        let mut cube = None;

        let kind = match pane {
            Pane::Plot(index) => {
                let plot = document.plots.get(index)?;
                let series = plot.series.clone()?;
                cube = series.shape.depth.map(|depth| {
                    let deep = document.data.table.columns()[depth.column].label();

                    text::cube_axes(&series.x.label, &series.y.label, &deep)
                });

                Kind::Scatter {
                    series,
                    view: plot.view,
                }
            }
            Pane::Histogram => {
                let state = document.histogram.as_ref()?;

                Kind::Histogram {
                    values: state.values.clone()?,
                    view: state.view,
                    bins: state.bins,
                    options: Options {
                        log: state.log,
                        normal: state.normal,
                        fit: state.fit,
                    },
                }
            }
        };

        Some(Self {
            title,
            layers,
            cube,
            kind,
        })
    }

    pub fn draw(self) -> Figure {
        self.draw_at(Layout::EXPORT)
    }

    pub(super) fn draw_at(self, layout: Layout) -> Figure {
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
            lines: Vec::new(),
            note: None,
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
                )
                .with_dots(dot(layout.scale));

                figure.body = Body::Density(shade_layers(&density, &self.layers));
                let flat = series.flat();
                figure.x = axis(
                    &series.x.label,
                    axes::series_rulers(flat, view.x, x_target, &series.x),
                );
                figure.y = axis(
                    &series.y.label,
                    axes::series_rulers(flat, view.y, y_target, &series.y),
                );
                if let Some(cube) = self.cube {
                    figure.x.title = cube;
                    figure.y.title.clear();
                }

                let size = (f64::from(area.width), f64::from(area.height));
                let guides = graticule::lines(series.guides(), view);
                let drawn = arrows::segments(&series, view, size);
                figure.lines = [(guides, theme::neutral(6)), (drawn, theme::neutral(11))]
                    .into_iter()
                    .flat_map(|(runs, colour)| {
                        runs.into_iter().map(move |run| Line {
                            points: run.into_iter().map(|(x, y)| (x, 1.0 - y)).collect(),
                            width: GUIDE_WIDTH,
                            colour: bytes(colour),
                        })
                    })
                    .collect();
            }
            Kind::Histogram {
                values,
                view,
                bins,
                options,
            } => {
                let selections: Vec<&Selection> =
                    self.layers.iter().map(|layer| &*layer.rows).collect();
                let histogram =
                    Histogram::new(&values.values, view.start, view.end, bins, &selections);
                let layering = !self.layers.is_empty();
                let fit = options
                    .fit
                    .then(|| histogram.gaussian(fitted_counts(&histogram, &self.layers)))
                    .flatten();
                let shape = Shape::new(&histogram, fit, view, options, &self.layers);

                figure.body = Body::Bars(
                    shape
                        .blocks
                        .iter()
                        .map(|block| Bar {
                            from: block.from,
                            to: block.to,
                            height: block.height,
                            colour: bytes(block.colour),
                        })
                        .collect(),
                );
                figure.lines = [
                    (&shape.outline, OUTLINE_WIDTH, theme::neutral(11)),
                    (&shape.curve, CURVE_WIDTH, theme::fit()),
                ]
                .into_iter()
                .filter(|(points, _, _)| !points.is_empty())
                .map(|(points, width, colour)| Line {
                    points: points.clone(),
                    width,
                    colour: bytes(colour),
                })
                .collect();
                figure.note = shape.note.clone().map(|text| Note {
                    text,
                    colour: bytes(theme::fit_ink()),
                });
                figure.x = axis(&values.label, axes::rulers(view, x_target, &values));
                figure.y = axis(shape.count_title(layering), shape.rulers(y_target));

                figure.legend = histogram::legend(&self.layers)
                    .into_iter()
                    .map(|(colour, label)| swatch(colour, &label))
                    .collect();
                figure.caption = text::missing_rows(
                    histogram.missing().saturating_sub(values.hidden),
                    histogram::missing_in_selection(&histogram, &self.layers),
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
