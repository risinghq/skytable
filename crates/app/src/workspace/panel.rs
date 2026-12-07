use gpui::{
    AnyElement, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::SETTINGS_WIDTH;
use crate::theme;

pub fn panel(
    id: &'static str,
    title: &'static str,
    close: impl IntoElement,
    sections: Vec<AnyElement>,
) -> Stateful<Div> {
    panel_with_footer(id, title, close, sections, None)
}

/// The footer stays below the scrolling sections, so its action is always in view.
pub fn panel_with_footer(
    id: &'static str,
    title: &'static str,
    close: impl IntoElement,
    sections: Vec<AnyElement>,
    footer: Option<AnyElement>,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("{id}-panel"))
        .role(Role::Complementary)
        .aria_label(title)
        .flex()
        .flex_col()
        .flex_none()
        .w(px(SETTINGS_WIDTH))
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(40.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .border_b_1()
                .border_color(theme::neutral(4))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-title")))
                        .role(Role::Heading)
                        .flex_1()
                        .text_size(theme::TEXT_TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(close),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-body")))
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(24.0))
                .p(px(16.0))
                .overflow_y_scroll()
                .children(sections),
        )
        .children(footer.map(|footer| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(8.0))
                .p(px(16.0))
                .border_t_1()
                .border_color(theme::neutral(4))
                .child(footer)
        }))
}

pub fn section_heading(id: &'static str, title: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .aria_level(2)
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

pub fn field() -> gpui::Div {
    div().flex().flex_col().gap(px(4.0))
}

pub fn label(content: &'static str) -> impl IntoElement {
    div()
        .text_size(theme::TEXT_SMALL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::neutral(11))
        .child(content)
}

pub fn hint(content: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(theme::TEXT_SMALL)
        .text_color(theme::neutral(11))
        .child(content.into())
}

pub fn error(id: &'static str, message: Option<&String>) -> Option<impl IntoElement> {
    message.map(|message| {
        div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Alert)
            .text_color(theme::danger_ink())
            .child(message.clone())
    })
}
