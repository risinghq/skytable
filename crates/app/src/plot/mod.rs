mod animation;
mod arrows;
mod axes;
mod figure;
mod graticule;
mod histogram;
mod range;
mod scatter;
mod view;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, BorderStyle, Bounds, ClickEvent, CursorStyle, DispatchPhase, ElementId,
    Entity, FontWeight, Hitbox, HitboxBehavior, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Role, ScrollEvent,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, outline, point, px,
};
use skytable_core::figure::INSET;

pub use animation::Animation;
pub use figure::Sketch;
pub use range::{Ranges, autoscale};

use crate::document::{Document, Fraction, Pane, Stroke};
use crate::widgets::{button, icon_button, toggle_button, tooltip};
use crate::{text, theme, timing};

const LEFT: Pixels = px(INSET.left);
const RIGHT: Pixels = px(INSET.right);
const TOP: Pixels = px(INSET.top);
const BOTTOM: Pixels = px(INSET.bottom);

const ZOOM_STEP: f64 = 1.5;
const WHEEL_LINE: Pixels = px(20.0);
const WHEEL_DOUBLING: f32 = 200.0;
const SMALLEST_BOX: Pixels = px(4.0);
const BOX_TINT: f32 = 0.12;
const HEADER_BUTTON_PADDING: Pixels = px(8.0);

#[derive(Default)]
pub struct Pointer {
    panning: Cell<Option<Point<Pixels>>>,
    press: Cell<Option<Press>>,
    zoom_tool: Cell<bool>,
}

#[derive(Clone, Copy)]
enum Press {
    Click(Point<Pixels>),
    Stroke,
    Box(Point<Pixels>, Point<Pixels>),
}

pub fn dot(scale: f32) -> usize {
    scale.round().max(1.0) as usize
}

struct Heading {
    title: String,
    name: String,
    help: &'static str,
}

fn heading(document: &Document, pane: Pane) -> Option<Heading> {
    match pane {
        Pane::Plot(index) => {
            let plot = document.plots.get(index)?;

            Some(Heading {
                title: text::plot_title(&document.data.table, plot.axes),
                name: text::plot_name(index),
                help: text::PLOT_HELP,
            })
        }
        Pane::Histogram => {
            let state = document.histogram.as_ref()?;
            let column = &document.data.table.columns()[state.column].name;

            Some(Heading {
                title: text::histogram_title(column),
                name: text::HISTOGRAM.into(),
                help: text::HISTOGRAM_HELP,
            })
        }
    }
}

fn id(name: &'static str, pane: Pane) -> ElementId {
    match pane {
        Pane::Plot(index) => (name, index).into(),
        Pane::Histogram => format!("{name}-histogram").into(),
    }
}

fn selector(name: &'static str, pane: Pane) -> String {
    match pane {
        Pane::Plot(index) => format!("{name}-{index}"),
        Pane::Histogram => format!("{name}-histogram"),
    }
}

pub fn pane(doc: &Entity<Document>, pane: Pane, pointer: &Rc<Pointer>, cx: &App) -> AnyElement {
    let Some(heading) = heading(doc.read(cx), pane) else {
        return div()
            .p(px(16.0))
            .text_color(theme::neutral(11))
            .child(text::NO_PLOT)
            .into_any_element();
    };

    let zoom = |factor: f64| {
        let doc = doc.clone();

        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| {
                document.zoom(pane, (0.5, 0.5), factor, cx);
            });
        }
    };
    let full = {
        let doc = doc.clone();

        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| document.reset_view(pane, cx));
        }
    };
    let zoom_tool = pointer.zoom_tool.get();
    let toggle_tool = {
        let pointer = pointer.clone();

        move |_: &ClickEvent, window: &mut Window, _: &mut App| {
            pointer.zoom_tool.set(!pointer.zoom_tool.get());
            window.refresh();
        }
    };

    // The title has a row of its own: beside the buttons a narrow pane leaves it no room.
    let title = div()
        .id(id("plot-title", pane))
        .role(Role::Heading)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_weight(FontWeight::SEMIBOLD)
        .tooltip(tooltip(heading.help))
        .child(heading.title);
    let controls = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(4.0))
        .child(
            icon_button(id("zoom-out", pane), "−", text::ZOOM_OUT).on_click(zoom(1.0 / ZOOM_STEP)),
        )
        .child(icon_button(id("zoom-in", pane), "+", text::ZOOM_IN).on_click(zoom(ZOOM_STEP)))
        .child(
            toggle_button(id("zoom-tool", pane), text::ZOOM_TOOL, zoom_tool)
                .px(HEADER_BUTTON_PADDING)
                .debug_selector(move || selector("zoom-tool", pane))
                .tooltip(tooltip(text::ZOOM_TOOL_HELP))
                .on_click(toggle_tool),
        )
        .child(
            button(id("full-view", pane), text::FULL_VIEW)
                .px(HEADER_BUTTON_PADDING)
                .debug_selector(move || selector("full-view", pane))
                .on_click(full),
        );
    let header = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(theme::neutral(4))
        .child(title)
        .child(controls);

    let drawing = {
        let doc = doc.clone();
        let pointer = pointer.clone();

        canvas(
            |bounds, window, _| window.insert_hitbox(inset(bounds), HitboxBehavior::Normal),
            move |_, hitbox, window, cx| {
                paint(&doc, pane, &pointer, &hitbox, window, cx);
            },
        )
        .size_full()
    };

    let debug = match pane {
        Pane::Plot(index) => format!("plot-{index}"),
        Pane::Histogram => "histogram".into(),
    };

    div()
        .id(id("plot", pane))
        .debug_selector(move || debug)
        .role(Role::Figure)
        .aria_label(heading.name)
        .flex()
        .flex_col()
        .size_full()
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .debug_selector(move || selector("drawing", pane))
                .flex_1()
                .min_h_0()
                .child(drawing),
        )
        .into_any_element()
}

fn paint(
    doc: &Entity<Document>,
    pane: Pane,
    pointer: &Rc<Pointer>,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    let start = Instant::now();
    let area = hitbox.bounds;

    window.paint_quad(fill(area, theme::neutral(1)));

    match pane {
        Pane::Plot(index) => scatter::paint(doc, index, area, window, cx),
        Pane::Histogram => histogram::paint(doc, area, window, cx),
    }

    if let Some(Press::Box(from, to)) = pointer.press.get() {
        paint_box(zoom_box(area, pane, (from, to)), window);
    }

    let cursor = if pointer.panning.get().is_some() {
        CursorStyle::ClosedHand
    } else {
        CursorStyle::Crosshair
    };
    window.set_cursor_style(cursor, hitbox);
    listen(doc.clone(), pane, hitbox.clone(), pointer.clone(), window);

    let painted = match pane {
        Pane::Plot(index) => format!("plot {index}"),
        Pane::Histogram => "histogram".into(),
    };
    timing::painted(&painted, start.elapsed());
}

pub fn inset(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(bounds.left() + LEFT, bounds.top() + TOP),
        point(
            (bounds.right() - RIGHT).max(bounds.left() + LEFT + px(1.0)),
            (bounds.bottom() - BOTTOM).max(bounds.top() + TOP + px(1.0)),
        ),
    )
}

pub fn fraction(area: Bounds<Pixels>, at: Point<Pixels>) -> Fraction {
    let fx = (at.x - area.left()) / area.size.width;
    let fy = (at.y - area.top()) / area.size.height;

    (f64::from(fx.clamp(0.0, 1.0)), f64::from(fy.clamp(0.0, 1.0)))
}

fn zoom_box(
    area: Bounds<Pixels>,
    pane: Pane,
    (from, to): (Point<Pixels>, Point<Pixels>),
) -> Bounds<Pixels> {
    let clamp = |at: Point<Pixels>| {
        point(
            at.x.clamp(area.left(), area.right()),
            at.y.clamp(area.top(), area.bottom()),
        )
    };
    let (from, to) = (clamp(from), clamp(to));

    match pane {
        Pane::Plot(_) => Bounds::from_corners(
            point(from.x.min(to.x), from.y.min(to.y)),
            point(from.x.max(to.x), from.y.max(to.y)),
        ),
        Pane::Histogram => Bounds::from_corners(
            point(from.x.min(to.x), area.top()),
            point(from.x.max(to.x), area.bottom()),
        ),
    }
}

fn moved(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    (to.x - from.x).abs().max((to.y - from.y).abs()) >= SMALLEST_BOX
}

fn paint_box(zone: Bounds<Pixels>, window: &mut Window) {
    let tint = gpui::Rgba {
        a: BOX_TINT,
        ..theme::accent()
    };

    window.paint_quad(fill(zone, tint));
    window.paint_quad(outline(zone, theme::accent(), BorderStyle::Dashed));
}

fn listen(
    doc: Entity<Document>,
    pane: Pane,
    hitbox: Hitbox,
    pointer: Rc<Pointer>,
    window: &mut Window,
) {
    let area = hitbox.bounds;

    window.on_mouse_event({
        let doc = doc.clone();
        let hitbox = hitbox.clone();
        let pointer = pointer.clone();

        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                return;
            }

            match event.button {
                MouseButton::Left if event.click_count >= 2 => {
                    pointer.press.set(None);
                    doc.update(cx, |document, cx| document.reset_view(pane, cx));
                }
                MouseButton::Left if event.modifiers.shift || pointer.zoom_tool.get() => {
                    pointer
                        .press
                        .set(Some(Press::Box(event.position, event.position)));
                    window.refresh();
                }
                MouseButton::Left => pointer.press.set(Some(Press::Click(event.position))),
                MouseButton::Right | MouseButton::Middle => {
                    pointer.panning.set(Some(event.position));
                    window.refresh();
                }
                _ => {}
            }
        }
    });

    window.on_mouse_event({
        let doc = doc.clone();
        let pointer = pointer.clone();

        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }

            match event.pressed_button {
                Some(MouseButton::Left) => match pointer.press.get() {
                    Some(Press::Box(from, _)) => {
                        pointer.press.set(Some(Press::Box(from, event.position)));
                        window.refresh();
                    }
                    Some(Press::Click(from)) if moved(from, event.position) => {
                        pointer.press.set(Some(Press::Stroke));
                        doc.update(cx, |document, cx| {
                            document.stroke(pane, Stroke::Begin(fraction(area, from)), cx);
                            document.stroke(
                                pane,
                                Stroke::Extend(fraction(area, event.position)),
                                cx,
                            );
                        });
                    }
                    Some(Press::Stroke) => doc.update(cx, |document, cx| {
                        document.stroke(pane, Stroke::Extend(fraction(area, event.position)), cx);
                    }),
                    Some(Press::Click(_)) | None => {}
                },
                Some(MouseButton::Right | MouseButton::Middle) => {
                    let Some(from) = pointer.panning.get() else {
                        return;
                    };
                    let by = (
                        f64::from((event.position.x - from.x) / area.size.width),
                        f64::from((event.position.y - from.y) / area.size.height),
                    );

                    pointer.panning.set(Some(event.position));
                    doc.update(cx, |document, cx| document.pan(pane, by, cx));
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
                    timing::drag_ended();

                    match pointer.press.take() {
                        Some(Press::Box(from, _)) => {
                            let zone = zoom_box(area, pane, (from, event.position));
                            let tall =
                                matches!(pane, Pane::Histogram) || zone.size.height >= SMALLEST_BOX;

                            if zone.size.width >= SMALLEST_BOX && tall {
                                doc.update(cx, |document, cx| {
                                    document.zoom_to(
                                        pane,
                                        fraction(area, zone.origin),
                                        fraction(area, zone.bottom_right()),
                                        cx,
                                    );
                                });
                            }
                            window.refresh();
                        }
                        Some(Press::Stroke) => {
                            doc.update(cx, |document, cx| document.stroke(pane, Stroke::End, cx));
                        }
                        Some(Press::Click(_)) | None => {}
                    }
                }
                MouseButton::Right | MouseButton::Middle if pointer.panning.take().is_some() => {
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

        doc.update(cx, |document, cx| document.zoom(pane, anchor, factor, cx));
    });
}
