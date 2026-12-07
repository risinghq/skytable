use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, px,
};

use super::{Side, Workspace};
use crate::document::Document;
use crate::widgets::{button, checkbox, disabled, tooltip};
use crate::{text, theme};

pub const HEIGHT: f32 = 48.0;
pub const NARROWEST: f32 = 1200.0;

pub fn render(
    workspace: &Workspace,
    doc: Option<&Entity<Document>>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let open = button("open", text::OPEN)
        .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)));

    let side = |id: &'static str, label: &'static str, selector: &'static str, side: Side| {
        let open = workspace.side == Some(side);

        button(id, label)
            .debug_selector(move || selector.into())
            .aria_expanded(open)
            .when(open, |button| {
                button
                    .bg(theme::accent_soft())
                    .border_color(theme::accent())
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_side(side, window, cx);
            }))
    };

    let archive = side("archive", text::ARCHIVE, "archive", Side::Archive);
    let crossmatch = side(
        "crossmatch",
        text::CROSSMATCH,
        "crossmatch",
        Side::Crossmatch,
    );

    let mut bar = div()
        .id("toolbar")
        .debug_selector(|| "toolbar".into())
        .role(Role::Toolbar)
        .aria_label(text::TOOLBAR)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .h(px(HEIGHT))
        .px(px(16.0))
        .bg(theme::neutral(1))
        .border_b_1()
        .border_color(theme::neutral(4))
        .child(open)
        .child(archive)
        .child(crossmatch);

    let Some(doc) = doc else {
        return bar;
    };

    let document = doc.read(cx);
    let selecting = !document.selection.is_empty();
    let only = document.only_selected;
    let shown = document.filtered_rows();
    let status = if selecting {
        text::selected(document.selection.count(), shown)
    } else if document.filter.shown().is_some() {
        text::shown(shown, document.total())
    } else {
        text::rows(document.total())
    };

    let name = div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_weight(FontWeight::SEMIBOLD)
        .child(document.data.name.clone());

    let only_selected = checkbox("only-selected", text::ONLY_SELECTED, only);
    let only_selected = if selecting || only {
        let doc = doc.clone();

        only_selected.on_click(move |_, _, cx| {
            doc.update(cx, |document, cx| document.set_only_selected(!only, cx));
        })
    } else {
        disabled(only_selected, text::NO_ROWS_SELECTED)
    };

    let clear = button("clear", text::CLEAR_SELECTION);
    let clear = if selecting || only {
        let doc = doc.clone();

        clear.on_click(move |_, _, cx| {
            doc.update(cx, |document, cx| document.clear_selection(cx));
        })
    } else {
        disabled(clear, text::NO_ROWS_SELECTED)
    };

    let expressions = side(
        "expressions",
        text::EXPRESSIONS,
        "expressions",
        Side::Expressions,
    );
    let settings = side("settings", text::PLOTS, "plot-settings", Side::Settings);
    let export = side("export", text::EXPORT, "export", Side::Export);

    let hint = div()
        .id("hint")
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_right()
        .text_color(theme::neutral(11))
        .when(!selecting, |hint| {
            hint.tooltip(tooltip(text::HINT)).child(text::HINT)
        });

    bar = bar
        .child(name)
        .child(hint)
        .child(
            div()
                .id("status")
                .role(Role::Status)
                .font_features(theme::tabular())
                .when(selecting, |status| status.font_weight(FontWeight::SEMIBOLD))
                .child(status),
        )
        .child(only_selected.debug_selector(|| "only-selected".into()))
        .child(clear.debug_selector(|| "clear".into()))
        .child(expressions)
        .child(settings)
        .child(export);

    bar
}
