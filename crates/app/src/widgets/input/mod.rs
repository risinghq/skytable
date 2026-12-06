mod element;
mod layout;

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Role, ScrollEvent, SharedString, UTF16Selection, Window, actions, div, point,
    prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;
use element::TextElement;
use layout::Layout;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Enter,
        Accept,
    ]
);

const CONTEXT: &str = "TextInput";

const SELECT_ALL_PASTE_COPY_CUT_ACCEPT: [&str; 5] = if cfg!(target_os = "macos") {
    ["cmd-a", "cmd-v", "cmd-c", "cmd-x", "cmd-enter"]
} else {
    ["ctrl-a", "ctrl-v", "ctrl-c", "ctrl-x", "ctrl-enter"]
};

const LINE_HEIGHT: Pixels = px(20.0);
const AREA_PADDING: Pixels = px(6.0);

pub fn bindings() -> Vec<KeyBinding> {
    let [select_all, paste, copy, cut, accept] = SELECT_ALL_PASTE_COPY_CUT_ACCEPT;

    vec![
        KeyBinding::new("backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
        KeyBinding::new("left", Left, Some(CONTEXT)),
        KeyBinding::new("right", Right, Some(CONTEXT)),
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", SelectDown, Some(CONTEXT)),
        KeyBinding::new(select_all, SelectAll, Some(CONTEXT)),
        KeyBinding::new("home", Home, Some(CONTEXT)),
        KeyBinding::new("end", End, Some(CONTEXT)),
        KeyBinding::new(paste, Paste, Some(CONTEXT)),
        KeyBinding::new(copy, Copy, Some(CONTEXT)),
        KeyBinding::new(cut, Cut, Some(CONTEXT)),
        KeyBinding::new("enter", Enter, Some(CONTEXT)),
        KeyBinding::new(accept, Accept, Some(CONTEXT)),
    ]
}

pub struct Submit;

pub struct Changed;

pub struct TextInput {
    focus: FocusHandle,
    content: SharedString,
    label: SharedString,
    placeholder: bool,
    rows: Option<usize>,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    layout: Option<Layout>,
    bounds: Option<Bounds<Pixels>>,
    scroll: Point<Pixels>,
    follow: bool,
    selecting: bool,
    error: Option<SharedString>,
    span: Option<Range<usize>>,
}

impl EventEmitter<Submit> for TextInput {}

impl EventEmitter<Changed> for TextInput {}

impl TextInput {
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            content: SharedString::default(),
            label: label.into(),
            placeholder: true,
            rows: None,
            selected: 0..0,
            reversed: false,
            marked: None,
            layout: None,
            bounds: None,
            scroll: point(px(0.0), px(0.0)),
            follow: true,
            selecting: false,
            error: None,
            span: None,
        }
    }

    pub fn labelled(mut self) -> Self {
        self.placeholder = false;
        self
    }

    pub fn multiline(mut self, rows: usize) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.content = text.to_string().into();
        self.selected = text.len()..text.len();
        self.reversed = false;
        self.marked = None;
        self.span = None;
        self.follow = true;
        cx.notify();
    }

    pub fn complete(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range.clone(), text);
        self.move_to(range.start + text.len(), window, cx);
        self.span = None;
    }

    pub fn set_error(
        &mut self,
        error: Option<SharedString>,
        span: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        self.error = error;
        self.span = span;
        cx.notify();
    }

    pub fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.move_to(self.previous_boundary(self.cursor()), window, cx);
        } else {
            self.move_to(self.selected.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.move_to(self.next_boundary(self.selected.end), window, cx);
        } else {
            self.move_to(self.selected.end, window, cx);
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        match self.row_away(-1.0) {
            Some(index) => self.move_to(index, window, cx),
            None => cx.propagate(),
        }
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        match self.row_away(1.0) {
            Some(index) => self.move_to(index, window, cx),
            None => cx.propagate(),
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor()), window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        match self.row_away(-1.0) {
            Some(index) => self.select_to(index, window, cx),
            None => cx.propagate(),
        }
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        match self.row_away(1.0) {
            Some(index) => self.select_to(index, window, cx),
            None => cx.propagate(),
        }
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.row_edge(px(0.0)).unwrap_or(0);
        self.move_to(start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.row_edge(Pixels::MAX).unwrap_or(self.content.len());
        self.move_to(end, window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.previous_boundary(self.cursor()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.next_boundary(self.cursor()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_some() {
            self.replace_text_in_range(None, "\n", window, cx);
        } else {
            cx.emit(Submit);
        }
    }

    fn accept(&mut self, _: &Accept, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Submit);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = text.replace("\r\n", "\n");
            let text = if self.rows.is_some() {
                text
            } else {
                text.replace('\n', " ")
            };

            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selecting = true;

        if event.modifiers.shift {
            self.select_to(self.index_for_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_position(event.position), window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selecting {
            self.select_to(self.index_for_position(event.position), window, cx);
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());

        self.scroll.y -= delta.y;
        self.follow = false;

        cx.stop_propagation();
        cx.notify();
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        self.follow = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset;
        } else {
            self.selected.end = offset;
        }

        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }

        self.follow = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn shown(&self) -> Option<&Layout> {
        self.layout
            .as_ref()
            .filter(|layout| layout.text == self.content)
    }

    fn row_away(&self, rows: f32) -> Option<usize> {
        self.rows?;

        let layout = self.shown()?;
        let caret = layout.position(self.cursor());
        let height = layout.line_height();

        Some(layout.index_for(point(caret.x, caret.y + height * (rows + 0.5))))
    }

    fn row_edge(&self, x: Pixels) -> Option<usize> {
        self.rows?;

        let layout = self.shown()?;
        let caret = layout.position(self.cursor());

        Some(layout.index_for(point(x, caret.y + layout.line_height() / 2.0)))
    }

    fn index_for_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(layout)) = (self.bounds.as_ref(), self.shown()) else {
            return 0;
        };
        let local = position - bounds.origin + self.scroll;

        if local.y < px(0.0) {
            return 0;
        }
        if local.y > layout.height() {
            return self.content.len();
        }

        layout.index_for(local)
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;

        for ch in self.content.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }

        utf8
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        let mut utf8 = 0;

        for ch in self.content.chars() {
            if utf8 >= offset {
                break;
            }
            utf8 += ch.len_utf8();
            utf16 += ch.len_utf16();
        }

        utf16
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < offset).then_some(index))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > offset).then_some(index))
            .unwrap_or(self.content.len())
    }

    fn replace(&mut self, range: Range<usize>, new_text: &str) {
        self.content =
            (self.content[..range.start].to_owned() + new_text + &self.content[range.end..]).into();
    }

    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.span = None;
        self.follow = true;

        window.notify_text_input_changed(&self.focus);
        cx.emit(Changed);
        cx.notify();
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range);
        actual.replace(self.range_to_utf16(&range));

        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = self.range_from_utf16(&range);
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());

        self.replace(range.clone(), new_text);
        self.selected = range.start + new_text.len()..range.start + new_text.len();
        self.reversed = false;
        self.marked = None;

        self.edited(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());

        self.replace(range.clone(), new_text);
        self.marked = (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());

        let start = self.offset_to_utf16(range.start);
        let length = new_text.encode_utf16().count();
        self.selected = new_selected
            .map(|selected| {
                self.range_from_utf16(
                    &(start + selected.start.min(length)..start + selected.end.min(length)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.reversed = false;

        self.edited(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.shown()?;
        let range = self.range_from_utf16(&range);
        let origin = bounds.origin - self.scroll;
        let start = layout.position(range.start);
        let end = layout.position(range.end);
        let right = if end.y == start.y { end.x } else { start.x };

        Some(Bounds::from_corners(
            origin + start,
            origin + point(right, start.y + layout.line_height()),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some(layout) = self.shown() else {
            return Vec::new();
        };
        let range = self.range_from_utf16(&range);
        let origin = bounds.origin - self.scroll;

        layout
            .rows(range, bounds.size.width)
            .into_iter()
            .map(|row| Bounds::new(origin + row.origin, row.size))
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.bounds?.localize(&point)?;
        let layout = self.shown()?;

        Some(self.offset_to_utf16(layout.index_for(local + self.scroll)))
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let border = match (&self.error, focused) {
            (Some(_), _) => theme::danger(),
            (None, true) => theme::accent(),
            (None, false) => theme::neutral(8),
        };
        let role = if self.rows.is_some() {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };

        div()
            .id("text-input")
            .role(role)
            .aria_label(self.label.clone())
            .aria_value(self.content.clone())
            .when_some(self.error.clone(), |input, error| {
                input.aria_description(error)
            })
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::accept))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .flex()
            .px(px(8.0))
            .rounded(theme::RADIUS)
            .border_1()
            .border_color(border)
            .bg(theme::neutral(1))
            .line_height(LINE_HEIGHT)
            .overflow_hidden()
            .map(|input| match self.rows {
                Some(_) => input
                    .items_start()
                    .py(AREA_PADDING)
                    .on_scroll(cx.listener(Self::on_scroll)),
                None => input.items_center().h(theme::CONTROL),
            })
            .child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
