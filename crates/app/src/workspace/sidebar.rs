use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, div, px,
};

use super::{SIDEBAR_WIDTHS, Workspace};
use crate::document::Document;
use crate::widgets::{disabled, icon_button, primary_button, tooltip};
use crate::{text, theme};

pub fn render(
    workspace: &Workspace,
    doc: Option<&Entity<Document>>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let tables = workspace.tables.iter().enumerate().map(|(index, open)| {
        let data = &open.doc.read(cx).data;
        let active = index == workspace.active;

        let select = item(
            ("table", index),
            data.name.clone(),
            text::rows(data.table.rows()),
            active,
        )
        .on_click(cx.listener(move |this, _, window, cx| this.activate(index, window, cx)));
        let close = icon_button(("close-table", index), "×", text::close_table(&data.name))
            .on_click(cx.listener(move |this, _, window, cx| this.close(index, window, cx)));

        row(select, close)
    });

    let loading = workspace.loading.iter().map(|loading| {
        div()
            .px(px(8.0))
            .h(theme::CONTROL)
            .flex()
            .items_center()
            .text_color(theme::neutral(11))
            .child(text::loading(&loading.name))
    });

    let empty = workspace.tables.is_empty() && workspace.loading.is_empty();

    div()
        .id("sidebar")
        .debug_selector(|| "sidebar".into())
        .role(Role::Navigation)
        .aria_label(text::SIDEBAR)
        .flex()
        .flex_col()
        .flex_shrink(1.0)
        .min_w(px(SIDEBAR_WIDTHS.0))
        .w(px(workspace.sizes.sidebar))
        .gap(px(4.0))
        .p(px(8.0))
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .overflow_y_scroll()
        .child(heading(text::TABLES))
        .children(tables)
        .children(loading)
        .when(empty, |sidebar| sidebar.child(note(text::NO_TABLES)))
        .when_some(doc, |sidebar, doc| {
            sidebar
                .child(div().h(px(16.0)))
                .child(heading(text::SELECTIONS))
                .child(selections(workspace, doc, cx))
        })
}

fn selections(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let document = doc.read(cx);
    let total = document.total();

    let save = primary_button("save-selection", text::SAVE_SELECTION);
    let save = if document.selection.is_empty() {
        disabled(save, text::SAVE_DISABLED).tooltip(tooltip(text::SAVE_DISABLED))
    } else {
        save.on_click(cx.listener(|this, _, _, cx| this.save(cx)))
    };

    let saved = document.saved.iter().enumerate().map(|(index, saved)| {
        let restore = {
            let doc = doc.clone();
            move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                doc.update(cx, |document, cx| document.restore(index, cx));
            }
        };
        let delete = {
            let doc = doc.clone();
            move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                doc.update(cx, |document, cx| document.delete(index, cx));
            }
        };
        let active = *saved.selection == *document.selection;

        let select = item(
            ("saved", index),
            saved.name.clone(),
            text::selected(saved.selection.count(), total),
            active,
        )
        .aria_description(text::restore_selection(&saved.name))
        .tooltip(tooltip(text::restore_selection(&saved.name)))
        .on_click(restore);
        let remove = icon_button(
            ("delete-saved", index),
            "×",
            text::delete_selection(&saved.name),
        )
        .on_click(delete);

        row(
            select.debug_selector(move || format!("saved-{index}")),
            remove.debug_selector(move || format!("delete-saved-{index}")),
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .debug_selector(|| "selection-name".into())
                .child(workspace.name.clone()),
        )
        .child(save.debug_selector(|| "save-selection".into()))
        .when(document.saved.is_empty(), |list| {
            list.child(note(text::NO_SELECTIONS))
        })
        .children(saved)
}

fn row(select: gpui::Stateful<Div>, action: gpui::Stateful<Div>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(select.flex_1().min_w_0())
        .child(action)
}

fn item(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    active: bool,
) -> gpui::Stateful<Div> {
    let name = name.into();

    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name.clone())
        .aria_selected(active)
        .focusable()
        .tab_stop(true)
        .flex()
        .items_center()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .focus_visible(|style| style.border_color(theme::accent()))
        .map(|item| {
            if active {
                item.bg(theme::accent_soft())
            } else {
                item.hover(|style| style.bg(theme::neutral(3)))
            }
        })
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .when(active, |name| name.font_weight(FontWeight::SEMIBOLD))
                        .child(name),
                )
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::neutral(11))
                        .font_features(theme::tabular())
                        .child(detail.into()),
                ),
        )
}

fn heading(title: &'static str) -> impl IntoElement {
    div()
        .id(title)
        .role(Role::Heading)
        .px(px(8.0))
        .py(px(4.0))
        .text_size(theme::TEXT_SMALL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::neutral(11))
        .child(title)
}

fn note(content: &'static str) -> impl IntoElement {
    div()
        .px(px(8.0))
        .text_size(theme::TEXT_SMALL)
        .text_color(theme::neutral(11))
        .child(content)
}
