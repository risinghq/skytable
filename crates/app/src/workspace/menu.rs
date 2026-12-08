use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyBinding,
    KeyDownEvent, ParentElement, Role, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Window, actions, anchored, deferred, div, point, px,
};
use skytable_core::table::Table;

use super::crossmatch::Pick;
use super::panel::label;
use super::{SETTINGS_WIDTH, Workspace};
use crate::document::Which;
use crate::theme;

actions!(menu, [Previous, Next, First, Last]);

const CONTEXT: &str = "Menu";
const MENU_HEIGHT: f32 = 320.0;
const AXES: usize = 4;
const TYPE_AHEAD_PAUSE: Duration = Duration::from_millis(800);

const OPERANDS: usize = 2;
const EXTRAS: usize = 2 * Extra::COUNT;

pub const FIELDS: usize = AXES + 1 + Pick::COUNT + OPERANDS + EXTRAS;

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("up", Previous, Some(CONTEXT)),
        KeyBinding::new("down", Next, Some(CONTEXT)),
        KeyBinding::new("home", First, Some(CONTEXT)),
        KeyBinding::new("end", Last, Some(CONTEXT)),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Axis(usize, Which),
    Histogram,
    Crossmatch(Pick),
    Combine(usize),
    Extra(usize, Extra),
}

/// A plot's optional columns. Their menus start with a "none" entry, so entry `i + 1` is column
/// `i`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    Depth,
    Arrow(Which),
}

impl Extra {
    const COUNT: usize = 3;

    fn index(self) -> usize {
        match self {
            Extra::Depth => 0,
            Extra::Arrow(which) => 1 + which as usize,
        }
    }
}

impl Field {
    pub fn index(self) -> usize {
        match self {
            Field::Axis(plot, which) => plot * 2 + which as usize,
            Field::Histogram => AXES,
            Field::Crossmatch(pick) => AXES + 1 + pick.index(),
            Field::Combine(slot) => AXES + 1 + Pick::COUNT + slot,
            Field::Extra(plot, extra) => {
                AXES + 1 + Pick::COUNT + OPERANDS + plot * Extra::COUNT + extra.index()
            }
        }
    }
}

pub struct Menu {
    field: Field,
    options: Vec<FocusHandle>,
    names: Vec<SharedString>,
    scroll: ScrollHandle,
    typed: Typed,
}

/// The letters typed while the menu is open. They expire after a pause, so a new word starts a
/// new search.
#[derive(Default)]
struct Typed {
    text: String,
    last: Option<Instant>,
}

impl Typed {
    fn push(&mut self, letters: &str, now: Instant) -> &str {
        let expired = self
            .last
            .is_none_or(|last| now.duration_since(last) > TYPE_AHEAD_PAUSE);
        if expired {
            self.text.clear();
        }

        self.text.push_str(letters);
        self.last = Some(now);

        &self.text
    }
}

/// The index of the first name that starts with the typed letters, ignoring case. A search for a
/// word already matched by the current option stays on it.
fn type_ahead(names: &[SharedString], typed: &str, from: usize) -> Option<usize> {
    let typed = typed.to_lowercase();
    let starts = |name: &SharedString| name.to_lowercase().starts_with(&typed);

    let after = names
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, name)| starts(name));
    let before = names
        .iter()
        .enumerate()
        .take(from)
        .find(|(_, name)| starts(name));

    after.or(before).map(|(index, _)| index)
}

pub struct Entry {
    pub name: SharedString,
    pub detail: Option<SharedString>,
}

impl Entry {
    pub fn columns(table: &Table) -> Vec<Entry> {
        table
            .columns()
            .iter()
            .map(|column| Entry {
                name: column.name.clone().into(),
                detail: column.unit.clone().map(Into::into),
            })
            .collect()
    }
}

pub struct Picker {
    pub field: Field,
    pub label: &'static str,
    pub description: String,
    pub entries: Vec<Entry>,
    pub current: Option<usize>,
    pub placeholder: &'static str,
    pub error: Option<String>,
}

impl Workspace {
    fn toggle_menu(
        &mut self,
        field: Field,
        current: Option<usize>,
        names: Vec<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = names.len();

        if self.menu.as_ref().is_some_and(|menu| menu.field == field) {
            self.close_menu(window, cx);
            return;
        }

        if count == 0 {
            return;
        }

        let options: Vec<FocusHandle> = (0..count)
            .map(|_| cx.focus_handle().tab_stop(true))
            .collect();
        let scroll = ScrollHandle::new();
        let at = current.unwrap_or(0).min(count - 1);

        options[at].focus(window, cx);
        scroll.scroll_to_item(at);
        self.menu = Some(Menu {
            field,
            options,
            names,
            scroll,
            typed: Typed::default(),
        });
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else {
            return;
        };

        self.fields[menu.field.index()].focus(window, cx);
        cx.notify();
    }

    fn move_in_menu(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.menu else {
            return;
        };

        let last = menu.options.len() as isize - 1;
        let target = match menu
            .options
            .iter()
            .position(|option| option.is_focused(window))
        {
            Some(at) => (at as isize).saturating_add(step).clamp(0, last),
            None => 0,
        } as usize;

        menu.options[target].focus(window, cx);
        menu.scroll.scroll_to_item(target);
        cx.notify();
    }

    fn type_in_menu(&mut self, letters: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menu else {
            return;
        };

        let from = menu
            .options
            .iter()
            .position(|option| option.is_focused(window))
            .unwrap_or(0);
        let typed = menu.typed.push(letters, Instant::now());
        let Some(target) = type_ahead(&menu.names, typed, from) else {
            return;
        };

        menu.options[target].focus(window, cx);
        menu.scroll.scroll_to_item(target);
        cx.notify();
    }

    fn choose(&mut self, field: Field, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(window, cx);

        match field {
            Field::Axis(plot, which) => {
                if let Some(doc) = self.document() {
                    doc.update(cx, |document, cx| {
                        document.set_column(plot, which, index, cx);
                    });
                }
            }
            Field::Histogram => {
                if let Some(doc) = self.document() {
                    doc.update(cx, |document, cx| {
                        document.set_histogram_column(index, cx);
                    });
                }
            }
            Field::Crossmatch(pick) => self.pick(pick, index, cx),
            Field::Combine(slot) => self.choose_operand(slot, index, cx),
            Field::Extra(plot, extra) => {
                let column = index.checked_sub(1);

                if let Some(doc) = self.document() {
                    doc.update(cx, |document, cx| match extra {
                        Extra::Depth => document.set_depth(plot, column, cx),
                        Extra::Arrow(which) => document.set_arrow(plot, which, column, cx),
                    });
                }
            }
        }
    }
}

impl Picker {
    pub fn render(self, workspace: &Workspace, cx: &Context<Workspace>) -> Div {
        let Picker {
            field,
            label: label_text,
            description,
            entries,
            current,
            placeholder,
            error: message,
        } = self;

        let menu = workspace.menu.as_ref().filter(|menu| menu.field == field);
        let open = menu.is_some();
        let key = field.index();
        let names: Vec<SharedString> = entries.iter().map(|entry| entry.name.clone()).collect();
        let shown = current.and_then(|index| entries.get(index)).map_or_else(
            || SharedString::from(placeholder),
            |entry| entry.name.clone(),
        );

        let choose = div()
            .id(("menu-field", key))
            .debug_selector(move || format!("menu-field-{key}"))
            .role(Role::ComboBox)
            .aria_label(description)
            .aria_expanded(open)
            .track_focus(&workspace.fields[key])
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(theme::CONTROL)
            .px(px(8.0))
            .rounded(theme::RADIUS)
            .border_1()
            .border_color(if message.is_some() {
                theme::danger()
            } else if open {
                theme::accent()
            } else {
                theme::neutral(6)
            })
            .focus_visible(|style| style.border_color(theme::accent()))
            .bg(theme::neutral(1))
            .hover(|style| style.bg(theme::neutral(3)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_menu(field, current, names.clone(), window, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(current.is_none(), |shown| {
                        shown.text_color(theme::neutral(11))
                    })
                    .child(shown),
            )
            .child(
                div()
                    .text_color(theme::neutral(11))
                    .child(if open { "↑" } else { "↓" }),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(label(label_text))
            .children(message.map(|message| {
                div()
                    .id(("menu-error", key))
                    .debug_selector(move || format!("menu-error-{key}"))
                    .role(Role::Alert)
                    .text_color(theme::danger_ink())
                    .child(message)
            }))
            .child(
                div()
                    .relative()
                    .child(choose)
                    .when_some(menu, |picker, menu| {
                        picker.child(options(entries, menu, current, cx))
                    }),
            )
    }
}

fn options(
    entries: Vec<Entry>,
    menu: &Menu,
    current: Option<usize>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let field = menu.field;

    let options = entries.into_iter().enumerate().map(|(index, entry)| {
        let chosen = Some(index) == current;
        let name = entry.name.clone();

        div()
            .id(("menu-option", index))
            .debug_selector(move || format!("menu-option-{name}"))
            .role(Role::ListBoxOption)
            .aria_label(entry.name.clone())
            .aria_selected(chosen)
            .track_focus(&menu.options[index])
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_h(theme::ROW)
            .px(px(8.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|style| style.border_color(theme::accent()))
            .cursor_pointer()
            .when(chosen, |option| {
                option
                    .bg(theme::accent_soft())
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .hover(|style| style.bg(theme::neutral(3)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose(field, index, window, cx);
            }))
            .child(div().flex_1().min_w_0().overflow_hidden().child(entry.name))
            .children(entry.detail.map(|detail| {
                div()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::neutral(11))
                    .font_features(theme::tabular())
                    .child(detail)
            }))
    });

    deferred(
        anchored()
            .offset(point(px(0.0), theme::CONTROL + px(4.0)))
            .snap_to_window_with_margin(px(8.0))
            .child(
                div()
                    .id("menu")
                    .role(Role::ListBox)
                    .key_context(CONTEXT)
                    .on_action(cx.listener(|this, _: &Previous, window, cx| {
                        this.move_in_menu(-1, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &Next, window, cx| {
                        this.move_in_menu(1, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &First, window, cx| {
                        this.move_in_menu(isize::MIN, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &Last, window, cx| {
                        this.move_in_menu(isize::MAX, window, cx);
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let keystroke = &event.keystroke;
                        let plain = !keystroke.modifiers.control && !keystroke.modifiers.platform;

                        if let Some(letters) = keystroke.key_char.as_deref().filter(|_| plain) {
                            this.type_in_menu(letters, window, cx);
                        }
                    }))
                    .track_scroll(&menu.scroll)
                    .occlude()
                    .w(px(SETTINGS_WIDTH - 32.0))
                    .max_h(px(MENU_HEIGHT))
                    .overflow_y_scroll()
                    .p(px(4.0))
                    .bg(theme::neutral(1))
                    .border_1()
                    .border_color(theme::neutral(6))
                    .rounded(theme::RADIUS)
                    .shadow_md()
                    .children(options),
            ),
    )
    .with_priority(2)
}
