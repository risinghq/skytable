use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::theme;

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .px(px(12.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme::neutral(6))
        .bg(theme::neutral(1))
        .text_color(theme::neutral(12))
        .cursor_pointer()
        .hover(|style| style.bg(theme::neutral(3)))
        .child(label.into())
        .on_click(on_click)
}
