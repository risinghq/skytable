mod axes;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, CursorStyle, DispatchPhase, Entity, FontWeight, Hitbox,
    HitboxBehavior, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, PathBuilder, Pixels, Point, Role, ScrollEvent,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, point, px,
};
use skytable_core::plot::View;

use crate::document::{Document, Fraction, Stroke};
use crate::widgets::{button, icon_button, tooltip};
use crate::{text, theme, timing};

const LEFT: Pixels = px(56.0);
const RIGHT: Pixels = px(16.0);
const TOP: Pixels = px(32.0);
const BOTTOM: Pixels = px(48.0);

const ZOOM_STEP: f64 = 1.5;
const WHEEL_LINE: Pixels = px(20.0);
const WHEEL_DOUBLING: f32 = 200.0;

pub type Panning = Rc<Cell<Option<Point<Pixels>>>>;

pub fn pane(doc: &Entity<Document>, index: usize, panning: &Panning, cx: &App) -> AnyElement {
    let document = doc.read(cx);
    let Some(plot) = document.plots.get(index) else {
        return div()
            .p(px(16.0))
            .text_color(theme::neutral(11))
            .child(text::NO_PLOT)
            .into_any_element();
    };

    let title = text::plot_title(&document.data.table, plot.axes);
    let zoom = |factor: f64| {
        let doc = doc.clone();

        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| {
                document.zoom(index, (0.5, 0.5), factor, cx);
            });
        }
    };
    let full = {
        let doc = doc.clone();

        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| document.reset_view(index, cx));
        }
    };

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .h(px(40.0))
        .border_b_1()
        .border_color(theme::neutral(4))
        .child(
            div()
                .id(("plot-title", index))
                .role(Role::Heading)
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_weight(FontWeight::SEMIBOLD)
                .tooltip(tooltip(text::PLOT_HELP))
                .child(title),
        )
        .child(
            icon_button(("zoom-out", index), "−", text::ZOOM_OUT).on_click(zoom(1.0 / ZOOM_STEP)),
        )
        .child(icon_button(("zoom-in", index), "+", text::ZOOM_IN).on_click(zoom(ZOOM_STEP)))
        .child(
            button(("full-view", index), text::FULL_VIEW)
                .debug_selector(move || format!("full-view-{index}"))
                .on_click(full),
        );

    let drawing = {
        let doc = doc.clone();
        let panning = panning.clone();

        canvas(
            |bounds, window, _| window.insert_hitbox(inset(bounds), HitboxBehavior::Normal),
            move |_, hitbox, window, cx| {
                paint(&doc, index, &panning, &hitbox, window, cx);
            },
        )
        .size_full()
    };

    div()
        .id(("plot", index))
        .debug_selector(move || format!("plot-{index}"))
        .role(Role::Figure)
        .aria_label(text::plot_name(index))
        .flex()
        .flex_col()
        .size_full()
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .overflow_hidden()
        .child(header)
        .child(div().flex_1().min_h_0().child(drawing))
        .into_any_element()
}

fn paint(
    doc: &Entity<Document>,
    index: usize,
    panning: &Panning,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    let start = Instant::now();
    let area = hitbox.bounds;
    let scale = window.scale_factor();
    let pixels = (
        (f32::from(area.size.width) * scale).round().max(1.0) as u32,
        (f32::from(area.size.height) * scale).round().max(1.0) as u32,
    );

    doc.update(cx, |document, cx| document.want_raster(index, pixels, cx));

    window.paint_quad(fill(area, theme::neutral(1)));

    let plot = &doc.read(cx).plots[index];
    let series = plot.series.clone();
    let view = plot.view;
    let lasso = plot.lasso.clone();
    let image = plot.raster.as_ref().and_then(|raster| {
        let current = series.as_ref()?.id == raster.key.series;
        let placed = placed(area, view, raster.key.view)?;

        current.then(|| (raster.image.clone(), placed))
    });

    if let Some((image, placed)) = image {
        window
            .paint_image(area, placed, Default::default(), image, 0, false)
            .ok();
    }

    if let Some(series) = &series {
        axes::paint(area, series, view, window, cx);
    }

    if !lasso.is_empty() {
        timing::lasso_frame();
    }
    paint_lasso(area, &lasso, window);

    let cursor = if panning.get().is_some() {
        CursorStyle::ClosedHand
    } else {
        CursorStyle::Crosshair
    };
    window.set_cursor_style(cursor, hitbox);
    listen(doc.clone(), index, hitbox.clone(), panning.clone(), window);

    timing::painted(index, start.elapsed());
}

fn placed(area: Bounds<Pixels>, view: View, drawn: View) -> Option<Bounds<Pixels>> {
    let left = view.x.fraction(drawn.x.start);
    let right = view.x.fraction(drawn.x.end);
    let top = view.y.fraction(drawn.y.start);
    let bottom = view.y.fraction(drawn.y.end);

    let finite = [left, right, top, bottom].iter().all(|f| f.is_finite());
    if !finite || left >= right || top >= bottom {
        return None;
    }

    let at = |fx: f64, fy: f64| {
        point(
            area.left() + area.size.width * fx as f32,
            area.top() + area.size.height * fy as f32,
        )
    };

    Some(Bounds::from_corners(at(left, top), at(right, bottom)))
}

fn inset(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(bounds.left() + LEFT, bounds.top() + TOP),
        point(
            (bounds.right() - RIGHT).max(bounds.left() + LEFT + px(1.0)),
            (bounds.bottom() - BOTTOM).max(bounds.top() + TOP + px(1.0)),
        ),
    )
}

fn fraction(area: Bounds<Pixels>, at: Point<Pixels>) -> Fraction {
    let fx = (at.x - area.left()) / area.size.width;
    let fy = (at.y - area.top()) / area.size.height;

    (f64::from(fx.clamp(0.0, 1.0)), f64::from(fy.clamp(0.0, 1.0)))
}

fn listen(
    doc: Entity<Document>,
    index: usize,
    hitbox: Hitbox,
    panning: Panning,
    window: &mut Window,
) {
    let area = hitbox.bounds;

    window.on_mouse_event({
        let doc = doc.clone();
        let hitbox = hitbox.clone();
        let panning = panning.clone();

        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                return;
            }

            match event.button {
                MouseButton::Left => doc.update(cx, |document, cx| {
                    document.stroke(index, Stroke::Begin(fraction(area, event.position)), cx);
                }),
                MouseButton::Right | MouseButton::Middle => {
                    panning.set(Some(event.position));
                    window.refresh();
                }
                _ => {}
            }
        }
    });

    window.on_mouse_event({
        let doc = doc.clone();
        let panning = panning.clone();

        move |event: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }

            match event.pressed_button {
                Some(MouseButton::Left) => doc.update(cx, |document, cx| {
                    document.stroke(index, Stroke::Extend(fraction(area, event.position)), cx);
                }),
                Some(MouseButton::Right | MouseButton::Middle) => {
                    let Some(from) = panning.get() else {
                        return;
                    };
                    let by = (
                        f64::from((event.position.x - from.x) / area.size.width),
                        f64::from((event.position.y - from.y) / area.size.height),
                    );

                    panning.set(Some(event.position));
                    doc.update(cx, |document, cx| document.pan(index, by, cx));
                }
                _ => {}
            }
        }
    });

    window.on_mouse_event({
        let doc = doc.clone();

        move |event: &MouseUpEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }

            match event.button {
                MouseButton::Left => {
                    timing::lasso_ended();
                    doc.update(cx, |document, cx| document.stroke(index, Stroke::End, cx));
                }
                MouseButton::Right | MouseButton::Middle if panning.take().is_some() => {
                    window.refresh();
                }
                _ => {}
            }
        }
    });

    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
            return;
        }

        let pixels = f32::from(event.delta.pixel_delta(WHEEL_LINE).y);
        let factor = 2f64.powf(f64::from(pixels / WHEEL_DOUBLING));
        let anchor = fraction(area, event.position);

        doc.update(cx, |document, cx| document.zoom(index, anchor, factor, cx));
    });
}

fn paint_lasso(area: Bounds<Pixels>, lasso: &[Fraction], window: &mut Window) {
    let [first, rest @ ..] = lasso else {
        return;
    };
    if rest.is_empty() {
        return;
    }

    let at = |&(fx, fy): &Fraction| {
        point(
            area.left() + area.size.width * fx as f32,
            area.top() + area.size.height * fy as f32,
        )
    };

    let mut path = PathBuilder::stroke(px(1.5));
    path.move_to(at(first));
    for vertex in rest {
        path.line_to(at(vertex));
    }
    path.close();

    if let Ok(path) = path.build() {
        window.paint_path(path, theme::accent());
    }
}
