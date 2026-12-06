use std::sync::Arc;

use gpui::{App, Bounds, Entity, Pixels, Rgba, Window, fill, point, px, size};
use skytable_core::plot::{Counts, Histogram, Scale};

use super::axes::{self, Anchor, Axis, Ruler};
use crate::document::{Document, Values};
use crate::{text, theme, timing};

const GAP_FROM: Pixels = px(4.0);
const CAPTION: Pixels = px(22.0);
const SWATCH: Pixels = px(8.0);
const SWATCH_GAP: Pixels = px(4.0);
const LEGEND_GAP: Pixels = px(12.0);

struct Drawn {
    view: Scale,
    log: bool,
    range: Option<(f64, f64)>,
    histogram: Option<Histogram>,
    values: Arc<Values>,
    selecting: bool,
}

pub fn paint(doc: &Entity<Document>, area: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    doc.update(cx, |document, cx| document.want_bins(cx));

    let Some(drawn) = drawn(doc, cx) else {
        return;
    };
    let counts = drawn
        .histogram
        .as_ref()
        .map(|histogram| Counts::new(histogram.tallest(), drawn.log));

    if let Some(range) = drawn.range {
        timing::drag_frame();
        paint_band(area, range, theme::accent_soft(), window);
    }

    if let (Some(histogram), Some(counts)) = (&drawn.histogram, counts) {
        let (all, selected) = if drawn.selecting {
            (theme::neutral(8), Some(theme::accent()))
        } else {
            (theme::neutral(11), None)
        };

        paint_bars(
            area,
            drawn.view,
            histogram,
            counts,
            histogram.all(),
            all,
            window,
        );
        if let Some(colour) = selected {
            paint_bars(
                area,
                drawn.view,
                histogram,
                counts,
                histogram.selected(),
                colour,
                window,
            );
        }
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
        rulers: counts
            .map(|counts| count_rulers(counts, axes::y_target(area.size.height.into())))
            .unwrap_or_default(),
        title: if drawn.selecting {
            ""
        } else {
            text::COUNT_AXIS
        },
    };
    axes::paint(area, &x, &y, window, cx);

    let caption_end = if drawn.selecting {
        paint_legend(area, window, cx)
    } else {
        area.left() + axes::width(text::COUNT_AXIS, theme::TEXT_BODY, window)
    };

    if let Some(histogram) = &drawn.histogram {
        let forms = text::missing_rows(
            histogram.missing().saturating_sub(drawn.values.hidden),
            drawn.selecting.then(|| histogram.missing_selected()),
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

    Some(Drawn {
        view: state.view,
        log: state.log,
        range: state.range,
        histogram: state.current().map(|binned| binned.histogram.clone()),
        values: state.values.clone()?,
        selecting: !document.selection.is_empty(),
    })
}

pub(super) fn count_rulers(counts: Counts, target: usize) -> Vec<Ruler> {
    counts
        .ticks(target)
        .into_iter()
        .map(|count| Ruler {
            fraction: 1.0 - counts.height(count),
            label: text::count(count as usize),
        })
        .collect()
}

fn paint_bars(
    area: Bounds<Pixels>,
    view: Scale,
    histogram: &Histogram,
    counts: Counts,
    heights: &[u32],
    colour: Rgba,
    window: &mut Window,
) {
    let width = area.size.width;
    let height = f64::from(area.size.height);

    for (bin, &count) in heights.iter().enumerate() {
        if count == 0 {
            continue;
        }

        let from = view.fraction(histogram.edge(bin));
        let to = view.fraction(histogram.edge(bin + 1));
        let (from, to) = (from.min(to).max(0.0), from.max(to).min(1.0));
        if from >= to {
            continue;
        }

        let left = area.left() + width * from as f32;
        let mut span = width * (to - from) as f32;
        if span >= GAP_FROM {
            span -= px(1.0);
        }

        let tall = px((counts.height(f64::from(count)) * height) as f32);
        let bar = Bounds::new(
            point(left, area.bottom() - tall),
            size(span.max(px(1.0)), tall),
        );

        window.paint_quad(fill(bar, colour));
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

fn paint_legend(area: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Pixels {
    let top = area.top() - CAPTION;
    let mut left = area.left();

    for (colour, label) in [
        (theme::neutral(8), text::ALL_ROWS),
        (theme::accent(), text::SELECTED_ROWS),
    ] {
        let swatch = Bounds::new(point(left, top + SWATCH_GAP), size(SWATCH, SWATCH));
        window.paint_quad(fill(swatch, colour));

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
