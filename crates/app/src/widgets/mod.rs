mod completion;
mod input;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, App, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Render, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Toggled, Window, div, px,
};

pub use completion::ExpressionField;
pub use input::{Submit, TextInput};

pub fn bindings() -> Vec<KeyBinding> {
    let mut bindings = input::bindings();
    bindings.extend(completion::bindings());

    bindings
}

use crate::theme;

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    let label = label.into();

    control(id, label.clone())
        .px(px(12.0))
        .border_color(theme::neutral(6))
        .bg(theme::neutral(1))
        .hover(|style| style.bg(theme::neutral(3)))
        .child(label)
}

pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    let label = label.into();

    control(id, label.clone())
        .px(px(12.0))
        .bg(theme::accent())
        .text_color(theme::on_accent())
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();

    control(id, label.clone())
        .w(theme::CONTROL)
        .justify_center()
        .text_color(theme::neutral(11))
        .hover(|style| style.bg(theme::neutral(3)).text_color(theme::neutral(12)))
        .tooltip(tooltip(label))
        .child(glyph)
}

pub fn toggle_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    let label = label.into();
    let toggled = if on { Toggled::True } else { Toggled::False };

    control(id, label.clone())
        .aria_toggled(toggled)
        .px(px(12.0))
        .map(|button| {
            if on {
                button
                    .bg(theme::accent_soft())
                    .border_color(theme::accent())
                    .text_color(theme::accent())
            } else {
                button
                    .bg(theme::neutral(1))
                    .border_color(theme::neutral(6))
                    .hover(|style| style.bg(theme::neutral(3)))
            }
        })
        .child(label)
}

pub fn disabled(element: Stateful<Div>, reason: impl Into<SharedString>) -> Stateful<Div> {
    element
        .opacity(0.5)
        .cursor_default()
        .aria_description(reason.into())
}

pub fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
) -> Stateful<Div> {
    let mark = mark(checked)
        .rounded(px(4.0))
        .text_size(theme::TEXT_SMALL)
        .text_color(theme::on_accent())
        .when(checked, |mark| mark.child("✓"));

    choice(id, Role::CheckBox, label.into(), checked, mark)
}

pub fn radio(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
) -> Stateful<Div> {
    let mark = mark(checked).rounded_full().when(checked, |mark| {
        mark.child(div().size(px(6.0)).rounded_full().bg(theme::on_accent()))
    });

    choice(id, Role::RadioButton, label.into(), checked, mark)
}

fn mark(checked: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.0))
        .border_1()
        .map(|mark| {
            if checked {
                mark.bg(theme::accent()).border_color(theme::accent())
            } else {
                mark.bg(theme::neutral(1)).border_color(theme::neutral(8))
            }
        })
}

fn choice(
    id: impl Into<ElementId>,
    role: Role,
    label: SharedString,
    checked: bool,
    mark: Div,
) -> Stateful<Div> {
    let toggled = if checked {
        Toggled::True
    } else {
        Toggled::False
    };

    div()
        .id(id)
        .role(role)
        .aria_label(label.clone())
        .aria_toggled(toggled)
        .focusable()
        .tab_stop(true)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(theme::CONTROL)
        .px(px(4.0))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .focus_visible(|style| style.border_color(theme::accent()))
        .child(mark)
        .child(label)
}

fn control(id: impl Into<ElementId>, label: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .flex()
        .flex_none()
        .items_center()
        .h(theme::CONTROL)
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .whitespace_nowrap()
        .focus_visible(|style| style.border_color(theme::accent()))
}

pub struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(320.0))
            .px(px(8.0))
            .py(px(4.0))
            .rounded(theme::RADIUS)
            .bg(theme::neutral(12))
            .text_color(theme::neutral(1))
            .font_family(theme::FONT)
            .text_size(theme::TEXT_SMALL)
            .child(self.0.clone())
    }
}

pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();

    move |_, cx| cx.new(|_| Tooltip(text.clone())).into()
}
