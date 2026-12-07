use std::sync::Arc;

use gpui::{App, Bounds, Entity, PathBuilder, Pixels, Point, Rgba, Window, fill, point, px, size};
use skytable_core::plot::{Counts, Gaussian, Histogram, Scale};
use skytable_core::table::rounded;

use super::axes::{self, Anchor, Axis, Ruler};
use crate::document::{Document, Layer, Values, fitted_counts};
use crate::theme::Ink;
use crate::{text, theme, timing};

const GAP_FROM: Pixels = px(4.0);
const CAPTION: Pixels = px(22.0);
const SWATCH: Pixels = px(8.0);
const SWATCH_GAP: Pixels = px(4.0);
const LEGEND_GAP: Pixels = px(12.0);
const NOTE_INSET: Pixels = px(6.0);
pub(super) const CURVE_SAMPLES: usize = 200;
pub(super) const CURVE_WIDTH: f32 = 2.0;
pub(super) const OUTLINE_WIDTH: f32 = 1.0;
const NOTE_ROOM: f64 = 0.15;

#[derive(Clone, Copy)]
pub(super) struct Options {
    pub log: bool,
    pub normal: bool,
    pub fit: bool,
}

pub(super) struct Block {
    pub from: f64,
    pub to: f64,
    pub height: f64,
    pub colour: Rgba,
}

pub(super) struct Shape {
    pub counts: Counts,
    pub normal: bool,
    pub blocks: Vec<Block>,
    pub outline: Vec<(f64, f64)>,
    pub curve: Vec<(f64, f64)>,
    pub note: Option<String>,
}

impl Shape {
    pub fn new(
        histogram: &Histogram,
        fit: Option<Gaussian>,
        view: Scale,
        options: Options,
        layers: &[Layer],
    ) -> Self {
        let peak = |counts: &[u32]| f64::from(counts.iter().copied().max().unwrap_or(0).max(1));
        let unit = |counts: &[u32]| {
            if options.normal { peak(counts) } else { 1.0 }
        };
        let all_unit = unit(histogram.all());
        let fitted_unit = unit(fitted_counts(histogram, layers));
        let layer_units: Vec<f64> = (0..histogram.layers())
            .map(|layer| unit(histogram.selected(layer)))
            .collect();

        let counts = if options.normal {
            Counts::normalised(1.0 / all_unit, options.log)
        } else {
            Counts::new(histogram.tallest(), options.log)
        };
        let counts = if options.fit {
            counts.with_room(NOTE_ROOM)
        } else {
            counts
        };

        let layering = !layers.is_empty();
        let base = if layering {
            theme::neutral(8)
        } else {
            theme::neutral(11)
        };

        let mut blocks = Vec::new();
        let mut present = Vec::with_capacity(layers.len());
        let block = |bin: usize, count: u32, unit: f64, colour: Rgba| Block {
            from: view.fraction(histogram.edge(bin)),
            to: view.fraction(histogram.edge(bin + 1)),
            height: counts.height(f64::from(count) / unit),
            colour,
        };

        for (bin, &count) in histogram.all().iter().enumerate() {
            if count > 0 {
                blocks.push(block(bin, count, all_unit, base));
            }

            present.clear();
            present.extend(
                (0..histogram.layers())
                    .map(|layer| (histogram.selected(layer)[bin], layer))
                    .filter(|&(count, _)| count > 0),
            );
            present.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

            blocks.extend(present.iter().map(|&(count, layer)| {
                block(bin, count, layer_units[layer], layers[layer].ink.solid())
            }));
        }

        let outline = if options.normal && layering {
            steps(histogram, view, counts, all_unit)
        } else {
            Vec::new()
        };

        let curve = match fit.filter(|_| options.fit) {
            Some(curve) => (0..=CURVE_SAMPLES)
                .map(|step| {
                    let x = step as f64 / CURVE_SAMPLES as f64;
                    let height = counts.height(curve.at(view.value(x)) / fitted_unit);

                    (x, height)
                })
                .collect(),
            None => Vec::new(),
        };

        let note = options.fit.then(|| match fit {
            Some(curve) => text::fit_summary(curve.mean, curve.sigma),
            None => text::NO_FIT.into(),
        });

        Self {
            counts,
            normal: options.normal,
            blocks,
            outline,
            curve,
            note,
        }
    }

    pub fn count_title(&self, layering: bool) -> &'static str {
        match (layering, self.normal) {
            (true, _) => "",
            (false, true) => text::NORMAL_AXIS,
            (false, false) => text::COUNT_AXIS,
        }
    }

    pub fn rulers(&self, target: usize) -> Vec<Ruler> {
        self.counts
            .ticks(target)
            .into_iter()
            .map(|count| Ruler {
                fraction: 1.0 - self.counts.height(count),
                label: if self.normal {
                    rounded(count).unwrap_or_default()
                } else {
                    text::count(count as usize)
                },
            })
            .collect()
    }
}

fn steps(histogram: &Histogram, view: Scale, counts: Counts, unit: f64) -> Vec<(f64, f64)> {
    let mut points = vec![(view.fraction(histogram.edge(0)), 0.0)];

    for (bin, &count) in histogram.all().iter().enumerate() {
        let height = counts.height(f64::from(count) / unit);

        points.push((view.fraction(histogram.edge(bin)), height));
        points.push((view.fraction(histogram.edge(bin + 1)), height));
    }

    points.push((view.fraction(histogram.edge(histogram.bins())), 0.0));
    points
}

pub(super) fn legend(layers: &[Layer]) -> Vec<(Rgba, String)> {
    if layers.is_empty() {
        return Vec::new();
    }

    let all = (theme::neutral(8), text::ALL_ROWS.to_string());
    let named = layers
        .iter()
        .map(|layer| (layer.ink.solid(), layer.name.clone()));

    std::iter::once(all).chain(named).collect()
}

pub(super) fn missing_in_selection(histogram: &Histogram, layers: &[Layer]) -> Option<usize> {
    layers
        .iter()
        .position(|layer| layer.ink == Ink::Selection)
        .map(|layer| histogram.missing_selected(layer))
}

struct Drawn {
    view: Scale,
    options: Options,
    range: Option<(f64, f64)>,
    binned: Option<(Histogram, Option<Gaussian>)>,
    layers: Arc<Vec<Layer>>,
    values: Arc<Values>,
}

pub fn paint(doc: &Entity<Document>, area: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    doc.update(cx, |document, cx| document.want_bins(cx));

    let Some(drawn) = drawn(doc, cx) else {
        return;
    };
    let layering = !drawn.layers.is_empty();
    let shape = drawn.binned.as_ref().map(|(histogram, fit)| {
        Shape::new(histogram, *fit, drawn.view, drawn.options, &drawn.layers)
    });

    if let Some(range) = drawn.range {
        timing::drag_frame();
        paint_band(area, range, theme::accent_soft(), window);
    }

    if let Some(shape) = &shape {
        paint_blocks(area, &shape.blocks, window);
        paint_line(
            area,
            &shape.outline,
            OUTLINE_WIDTH,
            theme::neutral(11),
            window,
        );
        paint_line(area, &shape.curve, CURVE_WIDTH, theme::fit(), window);
    }

    if let Some(range) = drawn.range {
        paint_edges(area, range, window);
    }

    let x = Axis {
        rulers: axes::rulers(
            drawn.view,
            axes::x_target(area.size.width.into()),
            &drawn.values,
        ),
        title: &drawn.values.label,
    };
    let y = Axis {
        rulers: shape
            .as_ref()
            .map(|shape| shape.rulers(axes::y_target(area.size.height.into())))
            .unwrap_or_default(),
        title: shape
            .as_ref()
            .map_or(text::COUNT_AXIS, |shape| shape.count_title(layering)),
    };
    axes::paint(area, &x, &y, window, cx);

    if let Some(note) = shape.as_ref().and_then(|shape| shape.note.as_ref()) {
        axes::text(
            note,
            theme::TEXT_SMALL,
            theme::fit_ink(),
            point(area.right() - NOTE_INSET, area.top() + NOTE_INSET),
            Anchor::End,
            window,
            cx,
        );
    }

    let caption_end = if layering {
        paint_legend(area, &legend(&drawn.layers), window, cx)
    } else {
        area.left() + axes::width(y.title, theme::TEXT_BODY, window)
    };

    if let Some((histogram, _)) = &drawn.binned {
        let forms = text::missing_rows(
            histogram.missing().saturating_sub(drawn.values.hidden),
            missing_in_selection(histogram, &drawn.layers),
        );
        let room = area.right() - caption_end - LEGEND_GAP;

        paint_missing(&forms, room, area, window, cx);
    }
}

fn paint_missing(
    forms: &[String],
    room: Pixels,
    area: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(missing) = forms
        .iter()
        .find(|form| axes::width(form, theme::TEXT_SMALL, window) <= room)
    else {
        return;
    };

    axes::text(
        missing,
        theme::TEXT_SMALL,
        theme::neutral(11),
        point(area.right(), area.top() - CAPTION),
        Anchor::End,
        window,
        cx,
    );
}

fn drawn(doc: &Entity<Document>, cx: &App) -> Option<Drawn> {
    let document = doc.read(cx);
    let state = document.histogram.as_ref()?;
    let binned = state.current();

    Some(Drawn {
        view: state.view,
        options: Options {
            log: state.log,
            normal: state.normal,
            fit: state.fit,
        },
        range: state.range,
        binned: binned.map(|binned| (binned.histogram.clone(), binned.fit)),
        layers: binned
            .map(|binned| binned.layers.clone())
            .unwrap_or_default(),
        values: state.values.clone()?,
    })
}

fn paint_blocks(area: Bounds<Pixels>, blocks: &[Block], window: &mut Window) {
    let width = area.size.width;
    let height = f64::from(area.size.height);

    for block in blocks {
        let (from, to) = (
            block.from.min(block.to).max(0.0),
            block.from.max(block.to).min(1.0),
        );
        if from >= to {
            continue;
        }

        let left = area.left() + width * from as f32;
        let mut span = width * (to - from) as f32;
        if span >= GAP_FROM {
            span -= px(1.0);
        }

        let tall = px((block.height * height) as f32);
        let bar = Bounds::new(
            point(left, area.bottom() - tall),
            size(span.max(px(1.0)), tall),
        );

        window.paint_quad(fill(bar, block.colour));
    }
}

fn paint_line(
    area: Bounds<Pixels>,
    points: &[(f64, f64)],
    width: f32,
    colour: Rgba,
    window: &mut Window,
) {
    let [first, rest @ ..] = points else {
        return;
    };
    if rest.is_empty() {
        return;
    }

    let at = |&(x, height): &(f64, f64)| -> Point<Pixels> {
        point(
            area.left() + area.size.width * x.clamp(0.0, 1.0) as f32,
            area.bottom() - area.size.height * height.clamp(0.0, 1.0) as f32,
        )
    };

    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(first));
    for vertex in rest {
        path.line_to(at(vertex));
    }

    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

fn paint_band(area: Bounds<Pixels>, (from, to): (f64, f64), colour: Rgba, window: &mut Window) {
    let (left, right) = (from.min(to), from.max(to));
    let band = Bounds::from_corners(
        point(area.left() + area.size.width * left as f32, area.top()),
        point(area.left() + area.size.width * right as f32, area.bottom()),
    );

    window.paint_quad(fill(band, colour));
}

fn paint_edges(area: Bounds<Pixels>, (from, to): (f64, f64), window: &mut Window) {
    for edge in [from, to] {
        let x = area.left() + area.size.width * edge as f32;
        let line = Bounds::new(point(x, area.top()), size(px(1.0), area.size.height));

        window.paint_quad(fill(line, theme::accent()));
    }
}

fn paint_legend(
    area: Bounds<Pixels>,
    entries: &[(Rgba, String)],
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let top = area.top() - CAPTION;
    let mut left = area.left();

    for (colour, label) in entries {
        let wide = SWATCH + SWATCH_GAP + axes::width(label, theme::TEXT_SMALL, window);
        if left + wide > area.right() {
            break;
        }

        let swatch = Bounds::new(point(left, top + SWATCH_GAP), size(SWATCH, SWATCH));
        window.paint_quad(fill(swatch, *colour));

        left += SWATCH + SWATCH_GAP;
        left += axes::text(
            label,
            theme::TEXT_SMALL,
            theme::neutral(11),
            point(left, top),
            Anchor::Start,
            window,
            cx,
        );
        left += LEGEND_GAP;
    }

    left - LEGEND_GAP
}
