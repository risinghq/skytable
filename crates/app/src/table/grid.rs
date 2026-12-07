use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, DragMoveEvent, EmptyView, Entity, FocusHandle,
    FontWeight, InteractiveElement, IntoElement, KeyBinding, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Role, ScrollEvent, Size, StatefulInteractiveElement, Styled, Window,
    actions, canvas, div, px, size,
};
use skytable_core::table::Direction;

use super::number_width;
use crate::document::{Document, Pick};
use crate::widgets::tooltip;
use crate::{text, theme, timing};

actions!(
    grid,
    [
        Up, Down, PageUp, PageDown, First, Last, ExtendUp, ExtendDown
    ]
);

const CONTEXT: &str = "Grid";
const HEADER: Pixels = px(44.0);
const BAR: Pixels = px(12.0);
const SHORTEST_THUMB: Pixels = px(24.0);

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(CONTEXT)),
        KeyBinding::new("home", First, Some(CONTEXT)),
        KeyBinding::new("end", Last, Some(CONTEXT)),
        KeyBinding::new("shift-up", ExtendUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", ExtendDown, Some(CONTEXT)),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Rows,
    Columns,
}

struct Dragging(Bar);

struct Layout {
    rows: usize,
    page: f64,
    top: f64,
    left: f32,
    max_top: f64,
    max_left: f32,
    number: f32,
    body: Size<Pixels>,
}

impl Layout {
    fn new(document: &Document, viewport: Size<Pixels>) -> Self {
        let rows = document.rows.len();
        let number = number_width(document.total());
        let content: f32 = document.data.widths.iter().sum();

        let body = size(
            (viewport.width - BAR - px(number)).max(px(0.0)),
            (viewport.height - HEADER - BAR).max(px(0.0)),
        );
        let page = f64::from(body.height / theme::ROW);
        let max_top = (rows as f64 - page).max(0.0);
        let max_left = (content - f32::from(body.width)).max(0.0);

        Self {
            rows,
            page,
            top: document.position.top.clamp(0.0, max_top),
            left: document.position.left.clamp(0.0, max_left),
            max_top,
            max_left,
            number,
            body,
        }
    }

    fn scrolled(&self, rows: f64, pixels: f32) -> (f64, f32) {
        (
            (self.top + rows).clamp(0.0, self.max_top),
            (self.left + pixels).clamp(0.0, self.max_left),
        )
    }
}

pub struct Grid {
    pub focus: FocusHandle,
    viewport: Rc<Cell<Size<Pixels>>>,
}

impl Grid {
    pub fn new<T>(cx: &mut Context<T>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            viewport: Rc::default(),
        }
    }

    pub fn render(&self, doc: &Entity<Document>, cx: &App) -> AnyElement {
        let document = doc.read(cx);
        let layout = Layout::new(document, self.viewport.get());

        let viewport = self.viewport.clone();
        let measure = canvas(
            move |bounds, window, _| {
                if viewport.get() != bounds.size {
                    viewport.set(bounds.size);
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        let scrolled = {
            let doc = doc.clone();
            let viewport = self.viewport.clone();

            move |event: &ScrollEvent, _: &mut Window, cx: &mut App| {
                let delta = event.delta.pixel_delta(theme::ROW);

                doc.update(cx, |document, cx| {
                    let layout = Layout::new(document, viewport.get());
                    let (top, left) =
                        layout.scrolled(-f64::from(delta.y / theme::ROW), -f32::from(delta.x));

                    timing::start("frame after a scroll");
                    document.scroll_to(top, left, cx);
                });
            }
        };

        div()
            .id("grid")
            .role(Role::Grid)
            .aria_label(text::TABLE_LABEL)
            .aria_row_count(layout.rows)
            .aria_column_count(document.data.table.columns().len())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .focus_visible(|style| style.border_color(theme::accent()))
            .map(|grid| self.keys(grid, doc, layout.page))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme::neutral(1))
            .border_1()
            .border_color(theme::neutral(4))
            .rounded(px(8.0))
            .on_scroll(scrolled)
            .on_drag_move(on_drag_bar(doc.clone()))
            .child(measure)
            .child(body(doc, document, &layout, &self.focus))
            .child(header(doc, document, &layout))
            .when(layout.rows == 0 && document.only_selected, |grid| {
                grid.child(
                    div()
                        .absolute()
                        .top(HEADER + px(16.0))
                        .left(px(16.0))
                        .text_color(theme::neutral(11))
                        .child(text::NO_ROWS_SELECTED),
                )
            })
            .child(scrollbar(Bar::Rows, &layout))
            .child(scrollbar(Bar::Columns, &layout))
            .into_any_element()
    }

    fn keys(
        &self,
        grid: gpui::Stateful<gpui::Div>,
        doc: &Entity<Document>,
        page: f64,
    ) -> gpui::Stateful<gpui::Div> {
        let page = (page.floor() as isize).max(1);
        let step = |delta: isize, pick: Pick| {
            let doc = doc.clone();

            move |_: &dyn gpui::Action, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| step(document, delta, pick, page, cx));
            }
        };
        let far = isize::MAX / 2;

        grid.on_action({
            let step = step(-1, Pick::Only);
            move |action: &Up, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(1, Pick::Only);
            move |action: &Down, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(-page, Pick::Only);
            move |action: &PageUp, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(page, Pick::Only);
            move |action: &PageDown, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(-far, Pick::Only);
            move |action: &First, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(far, Pick::Only);
            move |action: &Last, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(-1, Pick::Extend);
            move |action: &ExtendUp, window, cx| step(action, window, cx)
        })
        .on_action({
            let step = step(1, Pick::Extend);
            move |action: &ExtendDown, window, cx| step(action, window, cx)
        })
    }
}

fn step(
    document: &mut Document,
    delta: isize,
    pick: Pick,
    page: isize,
    cx: &mut Context<Document>,
) {
    let rows = document.rows.len();
    if rows == 0 {
        return;
    }

    let last = rows as isize - 1;
    let target = match document.position.cursor {
        Some(cursor) => (cursor as isize).saturating_add(delta).clamp(0, last),
        None if delta < 0 => last.min(document.position.top as isize),
        None => (document.position.top as isize).clamp(0, last),
    } as usize;

    document.pick(target, pick, cx);

    let visible = page.max(1) as f64;
    let top = document.position.top;
    let top = if (target as f64) < top {
        target as f64
    } else if target as f64 > top + visible - 1.0 {
        target as f64 - visible + 1.0
    } else {
        top
    };

    let left = document.position.left;
    document.scroll_to(top, left, cx);
}

fn header(doc: &Entity<Document>, document: &Document, layout: &Layout) -> impl IntoElement {
    let table = &document.data.table;

    let cells = visible_columns(document, layout).map(|(index, x, width)| {
        let column = &table.columns()[index];
        let arrow = match document.sort {
            Some((sorted, Direction::Ascending)) if sorted == index => Some("↑"),
            Some((sorted, Direction::Descending)) if sorted == index => Some("↓"),
            _ => None,
        };
        let doc = doc.clone();

        div()
            .id(("column", index))
            .debug_selector(|| format!("column-{}", column.name))
            .role(Role::ColumnHeader)
            .aria_label(column.name.clone())
            .tooltip(tooltip(text::sort_hint(&column.name)))
            .absolute()
            .left(px(x))
            .top_0()
            .w(px(width))
            .h(HEADER)
            .flex()
            .flex_col()
            .items_end()
            .justify_center()
            .px(px(8.0))
            .border_r_1()
            .border_color(theme::neutral(3))
            .cursor_pointer()
            .hover(|style| style.bg(theme::neutral(3)))
            .on_click(move |_, _, cx| {
                doc.update(cx, |document, cx| document.sort_by(index, cx));
            })
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .children(arrow.map(|arrow| div().text_color(theme::accent()).child(arrow)))
                    .child(column.name.clone()),
            )
            .child(
                div()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::neutral(11))
                    .whitespace_nowrap()
                    .child(column.shown_unit().unwrap_or_default()),
            )
    });

    div()
        .absolute()
        .top_0()
        .left_0()
        .right(BAR)
        .h(HEADER)
        .bg(theme::neutral(2))
        .border_b_1()
        .border_color(theme::neutral(6))
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(layout.number))
                .right_0()
                .h(HEADER)
                .overflow_hidden()
                .children(cells),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(layout.number))
                .h(HEADER)
                .flex()
                .items_center()
                .justify_end()
                .px(px(8.0))
                .bg(theme::neutral(2))
                .border_r_1()
                .border_color(theme::neutral(6))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::ROW_NUMBER),
        )
}

fn body(
    doc: &Entity<Document>,
    document: &Document,
    layout: &Layout,
    focus: &FocusHandle,
) -> impl IntoElement {
    let table = &document.data.table;
    let first = layout.top.floor() as usize;
    let shift = (layout.top - first as f64) as f32 * f32::from(theme::ROW);
    let shown = (layout.page.ceil() as usize + 1).min(layout.rows.saturating_sub(first));
    let columns: Vec<(usize, f32, f32)> = visible_columns(document, layout).collect();
    let width_count = table.columns().len();

    let rows = (first..first + shown).filter_map(|index| {
        let row = document.rows.get(index)?;
        let selected = document.selection.contains(row);
        let cursor = document.position.cursor == Some(index);
        let top = theme::ROW * (index - first) as f32 - px(shift);

        let cells = columns.iter().map(|&(column, x, width)| {
            let cell = table.columns()[column].cell(row);
            let missing = cell.is_none();
            let spoken = cell.clone().unwrap_or_else(|| text::MISSING_LABEL.into());

            div()
                .id(("cell", index * width_count + column))
                .role(Role::Cell)
                .aria_label(spoken)
                .absolute()
                .left(px(layout.number + x))
                .top_0()
                .w(px(width))
                .h(theme::ROW)
                .flex()
                .items_center()
                .justify_end()
                .px(px(8.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .when(missing, |cell| cell.text_color(theme::neutral(11)))
                .child(cell.unwrap_or_else(|| text::MISSING.into()))
        });

        let number = div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(layout.number))
            .h(theme::ROW)
            .flex()
            .items_center()
            .justify_end()
            .px(px(8.0))
            .bg(if selected {
                theme::accent_soft()
            } else {
                theme::neutral(2)
            })
            .border_r_1()
            .border_color(theme::neutral(6))
            .text_color(theme::neutral(11))
            .child(text::count(row + 1))
            .when(selected, |number| {
                number.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .w(px(4.0))
                        .h_full()
                        .bg(theme::accent()),
                )
            });

        let doc = doc.clone();
        let focus = focus.clone();

        Some(
            div()
                .id(("row", index))
                .role(Role::Row)
                .aria_label(text::row_label(row))
                .aria_selected(selected)
                .aria_row_index(index + 1)
                .absolute()
                .left_0()
                .right_0()
                .top(top)
                .h(theme::ROW)
                .border_b_1()
                .border_color(theme::neutral(3))
                .when(selected, |row| row.bg(theme::accent_soft()))
                .when(cursor, |row| row.border_1().border_color(theme::accent()))
                .hover(|style| style.bg(theme::neutral(3)))
                .on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, window, cx| {
                        let pick = if event.modifiers.secondary(cx) {
                            Pick::Toggle
                        } else if event.modifiers.shift {
                            Pick::Extend
                        } else {
                            Pick::Only
                        };

                        window.focus(&focus, cx);
                        doc.update(cx, |document, cx| document.pick(index, pick, cx));
                    },
                )
                .children(cells)
                .child(number),
        )
    });

    div()
        .absolute()
        .top(HEADER)
        .left_0()
        .right(BAR)
        .h(layout.body.height)
        .overflow_hidden()
        .font_features(theme::tabular())
        .children(rows)
}

fn visible_columns<'a>(
    document: &'a Document,
    layout: &'a Layout,
) -> impl Iterator<Item = (usize, f32, f32)> + 'a {
    let view = f32::from(layout.body.width);

    document
        .data
        .widths
        .iter()
        .scan(0.0, |x, &width| {
            let at = *x;
            *x += width;
            Some((at, width))
        })
        .enumerate()
        .filter_map(move |(index, (at, width))| {
            let x = at - layout.left;
            (x + width > 0.0 && x < view).then_some((index, x, width))
        })
}

fn scrollbar(bar: Bar, layout: &Layout) -> impl IntoElement {
    let (track, page, position, total) = match bar {
        Bar::Rows => (
            layout.body.height,
            layout.page,
            layout.top,
            layout.rows as f64,
        ),
        Bar::Columns => (
            layout.body.width,
            f64::from(layout.body.width),
            f64::from(layout.left),
            f64::from(layout.body.width) + f64::from(layout.max_left),
        ),
    };

    let visible = if total > 0.0 {
        (page / total).min(1.0)
    } else {
        1.0
    };
    let thumb = (track * visible as f32).max(SHORTEST_THUMB).min(track);
    let room = track - thumb;
    let maximum = (total - page).max(0.0);
    let offset = if maximum > 0.0 {
        room * (position / maximum) as f32
    } else {
        px(0.0)
    };

    let (label, track_div) = match bar {
        Bar::Rows => (
            text::SCROLL_ROWS,
            div()
                .absolute()
                .right_0()
                .top(HEADER)
                .w(BAR)
                .h(layout.body.height),
        ),
        Bar::Columns => (
            text::SCROLL_COLUMNS,
            div()
                .absolute()
                .bottom_0()
                .left(px(layout.number))
                .h(BAR)
                .w(layout.body.width),
        ),
    };

    let handle = div()
        .id(match bar {
            Bar::Rows => "rows-scrollbar",
            Bar::Columns => "columns-scrollbar",
        })
        .role(Role::ScrollBar)
        .aria_label(label)
        .aria_numeric_value(position)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(maximum)
        .absolute()
        .rounded(px(4.0))
        .bg(theme::neutral(8))
        .hover(|style| style.bg(theme::neutral(11)))
        .on_drag(Dragging(bar), |_, _, _, cx| cx.new(|_| EmptyView))
        .map(|handle| match bar {
            Bar::Rows => handle.top(offset).left(px(2.0)).w(px(8.0)).h(thumb),
            Bar::Columns => handle.left(offset).top(px(2.0)).h(px(8.0)).w(thumb),
        });

    track_div
        .bg(theme::neutral(2))
        .when(maximum > 0.0, |track| track.child(handle))
}

fn on_drag_bar(doc: Entity<Document>) -> impl Fn(&DragMoveEvent<Dragging>, &mut Window, &mut App) {
    move |event, _, cx| {
        let Dragging(bar) = *event.drag(cx);
        let bounds = event.bounds;
        let at = event.event.position;

        doc.update(cx, |document, cx| {
            let layout = Layout::new(document, bounds.size);
            let (top, left) = match bar {
                Bar::Rows => {
                    let track = f32::from(layout.body.height);
                    let fraction = f32::from(at.y - bounds.top() - HEADER) / track.max(1.0);
                    (
                        f64::from(fraction.clamp(0.0, 1.0)) * layout.max_top,
                        layout.left,
                    )
                }
                Bar::Columns => {
                    let track = f32::from(layout.body.width);
                    let fraction =
                        f32::from(at.x - bounds.left() - px(layout.number)) / track.max(1.0);
                    (layout.top, fraction.clamp(0.0, 1.0) * layout.max_left)
                }
            };

            timing::start("frame after a scrollbar drag");
            document.scroll_to(top, left, cx);
        });
    }
}
