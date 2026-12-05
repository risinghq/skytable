use gpui::{
    App, Bounds, Hsla, Pixels, Point, SharedString, TextAlign, TextRun, Window, fill, font,
    outline, point, px, size,
};
use skytable_core::plot::{Ticks, ticks};

use crate::dataset::{Axes, Axis};
use crate::theme;

const TICK: Pixels = px(5.0);
const GAP: Pixels = px(4.0);

#[derive(Clone, Copy)]
enum Anchor {
    Start,
    Middle,
    End,
}

pub fn paint(area: Bounds<Pixels>, axes: &Axes, window: &mut Window, cx: &mut App) {
    let (x_axis, y_axis) = (&axes.x, &axes.y);
    let line = theme::neutral(8);
    let muted = theme::neutral(11);
    let ink = theme::neutral(12);

    window.paint_quad(outline(area, theme::neutral(6), Default::default()));

    let width = f32::from(area.size.width);
    let height = f32::from(area.size.height);
    let bottom = area.bottom();
    let left = area.left();

    let x_ticks = ticks(
        x_axis.scale.low(),
        x_axis.scale.high(),
        (width / 90.0).max(2.0) as usize,
    );
    for &value in &x_ticks.values {
        let x = left + px(x_axis.scale.fraction(value) as f32 * width);

        window.paint_quad(fill(
            Bounds::new(point(x, bottom), size(px(1.0), TICK)),
            line,
        ));
        text(
            &label(&x_ticks, x_axis, value),
            theme::TEXT_SMALL,
            muted,
            point(x, bottom + TICK + GAP),
            Anchor::Middle,
            window,
            cx,
        );
    }

    let y_ticks = ticks(
        y_axis.scale.low(),
        y_axis.scale.high(),
        (height / 60.0).max(2.0) as usize,
    );
    for &value in &y_ticks.values {
        let y = area.top() + px(y_axis.scale.fraction(value) as f32 * height);

        window.paint_quad(fill(
            Bounds::new(point(left - TICK, y), size(TICK, px(1.0))),
            line,
        ));
        text(
            &label(&y_ticks, y_axis, value),
            theme::TEXT_SMALL,
            muted,
            point(left - TICK - GAP, y - theme::TEXT_SMALL * 0.65),
            Anchor::End,
            window,
            cx,
        );
    }

    text(
        &x_axis.label,
        theme::TEXT_BODY,
        ink,
        point(left + area.size.width / 2.0, bottom + px(24.0)),
        Anchor::Middle,
        window,
        cx,
    );
    text(
        &y_axis.label,
        theme::TEXT_BODY,
        ink,
        point(left, area.top() - px(24.0)),
        Anchor::Start,
        window,
        cx,
    );
}

fn label(ticks: &Ticks, axis: &Axis, value: f64) -> String {
    match axis.period {
        Some(period) => ticks.label(value.rem_euclid(period)),
        None => ticks.label(value),
    }
}

fn text(
    content: &str,
    font_size: Pixels,
    colour: impl Into<Hsla>,
    at: Point<Pixels>,
    anchor: Anchor,
    window: &mut Window,
    cx: &mut App,
) {
    let mut style = font(theme::FONT);
    style.features = theme::tabular();

    let run = TextRun {
        len: content.len(),
        font: style,
        color: colour.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(content.to_string()),
        font_size,
        &[run],
        None,
    );

    let shift = match anchor {
        Anchor::Start => px(0.0),
        Anchor::Middle => line.width / 2.0,
        Anchor::End => line.width,
    };
    let height = font_size * 1.3;

    line.paint(
        point(at.x - shift, at.y),
        height,
        TextAlign::Left,
        None,
        window,
        cx,
    )
    .ok();
}
