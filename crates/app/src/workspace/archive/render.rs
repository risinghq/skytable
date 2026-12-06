use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, px,
};

use super::query::Step;
use super::{Archive, Outcome};
use crate::widgets::{button, icon_button, primary_button};
use crate::workspace::panel::{error, field, hint, label, panel};
use crate::workspace::{Side, Workspace};
use crate::{text, theme};

const LIMIT_WIDTH: f32 = 120.0;

pub fn render(workspace: &Workspace, cx: &Context<Workspace>) -> impl IntoElement {
    let archive = &workspace.archive;

    let close = icon_button("close-archive", "×", text::CLOSE_ARCHIVE).on_click(cx.listener(
        |this, _, window, cx| {
            this.toggle_side(Side::Archive, window, cx);
        },
    ));

    let sections = vec![
        adql_section(archive, cx),
        limit_section(archive),
        run_section(archive, cx),
    ];

    panel("archive", text::ARCHIVE_TITLE, close, sections)
}

fn adql_section(archive: &Archive, cx: &Context<Workspace>) -> AnyElement {
    let example = button("query-example", text::EXAMPLE)
        .debug_selector(|| "query-example".into())
        .on_click(cx.listener(|this, _, window, cx| this.use_example(window, cx)));

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            field()
                .child(label(text::ADQL))
                .child(hint(text::ADQL_HINT))
                .children(error("adql-error", archive.adql_error.as_ref()))
                .child(
                    div()
                        .debug_selector(|| "adql-input".into())
                        .child(archive.adql.clone()),
                ),
        )
        .child(
            field()
                .child(div().flex().child(example))
                .child(hint(text::EXAMPLE_HINT)),
        )
        .into_any_element()
}

fn limit_section(archive: &Archive) -> AnyElement {
    field()
        .child(label(text::LIMIT))
        .child(hint(text::LIMIT_HINT))
        .children(error("limit-error", archive.limit_error.as_ref()))
        .child(
            div()
                .debug_selector(|| "limit-input".into())
                .w(px(LIMIT_WIDTH))
                .child(archive.limit.clone()),
        )
        .into_any_element()
}

fn run_section(archive: &Archive, cx: &Context<Workspace>) -> AnyElement {
    let action = match &archive.running {
        Some(_) => button("cancel-query", text::CANCEL_QUERY)
            .debug_selector(|| "cancel-query".into())
            .on_click(cx.listener(|this, _, _, cx| this.cancel_query(cx))),
        None => primary_button("run-query", text::RUN_QUERY)
            .debug_selector(|| "run-query".into())
            .on_click(cx.listener(|this, _, window, cx| this.run_query(window, cx))),
    };

    let progress = archive.running.as_ref().map(|running| {
        status(match running.step {
            Step::Sending => text::SENDING,
            Step::Waiting(phase) => text::phase(phase),
            Step::Downloading => text::DOWNLOADING,
        })
    });

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().flex().child(action))
        .children(progress)
        .children(archive.outcome.as_ref().and_then(outcome))
        .into_any_element()
}

fn outcome(outcome: &Outcome) -> Option<AnyElement> {
    match outcome {
        Outcome::Opened {
            name,
            rows,
            truncated,
        } => Some(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(status(text::opened(name, *rows)))
                .children(truncated.map(warning))
                .into_any_element(),
        ),
        Outcome::Failed(message) => {
            error("query-error", Some(message)).map(IntoElement::into_any_element)
        }
        Outcome::Cancelled => Some(status(text::CANCELLED)),
    }
}

fn status(message: impl Into<gpui::SharedString>) -> AnyElement {
    div()
        .id("query-status")
        .role(Role::Status)
        .text_color(theme::neutral(11))
        .child(message.into())
        .into_any_element()
}

fn warning(limit: u64) -> AnyElement {
    div()
        .id("query-truncated")
        .debug_selector(|| "query-truncated".into())
        .role(Role::Alert)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(12.0))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(theme::warning_line())
        .bg(theme::warning_soft())
        .text_color(theme::warning_ink())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::LIMIT_REACHED_TITLE),
        )
        .child(text::limit_reached(limit))
        .into_any_element()
}
