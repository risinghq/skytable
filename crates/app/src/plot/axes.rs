use gpui::{
    App, Bounds, Hsla, Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun, Window, fill,
    font, outline, point, px, size,
};
use skytable_core::plot::{Projection, Scale, ticks};

use crate::document::Values;
use crate::theme;

const TICK: Pixels = px(5.0);
const GAP: Pixels = px(4.0);
const X_SPACING: f32 = 90.0;
const Y_SPACING: f32 = 60.0;

#[derive(Clone, Copy)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

pub struct Ruler {
    pub fraction: f64,
    pub label: String,
}

pub struct Axis<'a> {
    pub rulers: Vec<Ruler>,
    pub title: &'a str,
}

pub fn x_target(width: f32) -> usize {
    (width / X_SPACING).max(2.0) as usize
}

pub fn y_target(height: f32) -> usize {
    (height / Y_SPACING).max(2.0) as usize
}

pub fn rulers(scale: Scale, target: usize, axis: &Values) -> Vec<Ruler> {
    let ticks = ticks(scale.low(), scale.high(), target);

    ticks
        .values
        .iter()
        .map(|&value| Ruler {
            fraction: scale.fraction(value),
            label: match axis.period {
                Some(period) => ticks.label(value.rem_euclid(period)),
                None => ticks.label(value),
            },
        })
        .collect()
}

/// The rulers of a series. A projected plot has no linear axes, so it has none.
pub fn series_rulers(
    projection: Projection,
    scale: Scale,
    target: usize,
    axis: &Values,
) -> Vec<Ruler> {
    if projection.is_plane() {
        rulers(scale, target, axis)
    } else {
        Vec::new()
    }
}

pub fn paint(area: Bounds<Pixels>, x: &Axis, y: &Axis, window: &mut Window, cx: &mut App) {
    let line = theme::neutral(8);
    let muted = theme::neutral(11);
    let ink = theme::neutral(12);

    window.paint_quad(outline(area, theme::neutral(6), Default::default()));

    let width = f32::from(area.size.width);
    let height = f32::from(area.size.height);
    let bottom = area.bottom();
    let left = area.left();

    for ruler in &x.rulers {
        let x = left + px(ruler.fraction as f32 * width);

        window.paint_quad(fill(
            Bounds::new(point(x, bottom), size(px(1.0), TICK)),
            line,
        ));
        text(
            &ruler.label,
            theme::TEXT_SMALL,
            muted,
            point(x, bottom + TICK + GAP),
            Anchor::Middle,
            window,
            cx,
        );
    }

    for ruler in &y.rulers {
        let y = area.top() + px(ruler.fraction as f32 * height);

        window.paint_quad(fill(
            Bounds::new(point(left - TICK, y), size(TICK, px(1.0))),
            line,
        ));
        text(
            &ruler.label,
            theme::TEXT_SMALL,
            muted,
            point(left - TICK - GAP, y - theme::TEXT_SMALL * 0.65),
            Anchor::End,
            window,
            cx,
        );
    }

    text(
        x.title,
        theme::TEXT_BODY,
        ink,
        point(left + area.size.width / 2.0, bottom + px(24.0)),
        Anchor::Middle,
        window,
        cx,
    );
    text(
        y.title,
        theme::TEXT_BODY,
        ink,
        point(left, area.top() - px(24.0)),
        Anchor::Start,
        window,
        cx,
    );
}

pub fn text(
    content: &str,
    font_size: Pixels,
    colour: impl Into<Hsla>,
    at: Point<Pixels>,
    anchor: Anchor,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let line = shape(content, font_size, colour.into(), window);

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

    line.width
}

pub fn width(content: &str, font_size: Pixels, window: &Window) -> Pixels {
    shape(content, font_size, Hsla::default(), window).width
}

fn shape(content: &str, font_size: Pixels, colour: Hsla, window: &Window) -> ShapedLine {
    let mut style = font(theme::FONT);
    style.features = theme::tabular();

    let run = TextRun {
        len: content.len(),
        font: style,
        color: colour,
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    window.text_system().shape_line(
        SharedString::from(content.to_string()),
        font_size,
        &[run],
        None,
    )
}
