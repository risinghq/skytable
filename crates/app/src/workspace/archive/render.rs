use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, px,
};

use super::cone::{CLUSTERS, Cluster};
use super::query::Step;
use super::{Archive, Outcome, Service};
use crate::widgets::{TextInput, button, icon_button, primary_button, radio};
use crate::workspace::panel::{error, field, hint, label, panel, section_heading};
use crate::workspace::{Side, Workspace};
use crate::{text, theme};

const LIMIT_WIDTH: f32 = 120.0;
const OUTCOME_HEIGHT: f32 = 160.0;

pub fn render(workspace: &Workspace, cx: &Context<Workspace>) -> impl IntoElement {
    let archive = &workspace.archive;

    let close = icon_button("close-archive", "×", text::CLOSE_ARCHIVE).on_click(cx.listener(
        |this, _, window, cx| {
            this.toggle_side(Side::Archive, window, cx);
        },
    ));

    let sections = vec![
        cone_section(archive, cx),
        adql_section(archive),
        limit_section(archive),
    ];

    panel("archive", text::ARCHIVE_TITLE, close, sections).child(run_section(archive, cx))
}

fn cone_section(archive: &Archive, cx: &Context<Workspace>) -> AnyElement {
    let cone = &archive.cone;
    let names: Vec<&str> = CLUSTERS.iter().map(Cluster::name).collect();

    let input = |label_text: &'static str, selector: &'static str, input: &Entity<TextInput>| {
        field().flex_1().min_w_0().child(label(label_text)).child(
            div()
                .debug_selector(move || selector.into())
                .child(input.clone()),
        )
    };

    let find = button("find-cluster", text::FIND_CLUSTER)
        .debug_selector(|| "find-cluster".into())
        .on_click(cx.listener(|this, _, window, cx| this.find_cluster(window, cx)));
    let write = button("write-cone", text::WRITE_CONE)
        .debug_selector(|| "write-cone".into())
        .on_click(cx.listener(|this, _, window, cx| this.write_cone(window, cx)));
    let errors = (!cone.errors.is_empty()).then(|| cone.errors.join(" "));

    let option = |id: &'static str, label: &'static str, service: Service| {
        radio(id, label, archive.service == service)
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |this, _, _, cx| this.set_service(service, cx)))
    };
    let services = div()
        .id("archive-service")
        .role(Role::RadioGroup)
        .aria_label(text::SERVICE)
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(label(text::SERVICE))
        .child(option("service-gaia", text::SERVICE_GAIA, Service::Gaia))
        .child(option(
            "service-vizier",
            text::SERVICE_VIZIER,
            Service::Vizier,
        ));

    let table = (archive.service == Service::Vizier).then(|| {
        field()
            .child(label(text::VIZIER_TABLE))
            .child(hint(text::VIZIER_HINT))
            .child(
                div()
                    .debug_selector(|| "vizier-table".into())
                    .child(archive.table.clone()),
            )
    });
    let looking_up = archive.looking_up.is_some().then(|| {
        div()
            .debug_selector(|| "looking-up".into())
            .child(hint(text::LOOKING_UP))
    });

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_heading("archive-cone", text::CONE))
        .child(services)
        .child(hint(text::CONE_HINT))
        .children(table)
        .child(
            field()
                .child(label(text::CLUSTER))
                .child(hint(text::cluster_hint(&names)))
                .children(looking_up)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .debug_selector(|| "cluster-input".into())
                                .child(cone.name.clone()),
                        )
                        .child(find),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(input(text::CONE_RA, "cone-ra", &cone.ra))
                .child(input(text::CONE_DEC, "cone-dec", &cone.dec))
                .child(input(text::CONE_RADIUS, "cone-radius", &cone.radius)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(input(text::CONE_PARALLAX, "cone-parallax", &cone.parallax))
                        .child(input(text::CONE_RUWE, "cone-ruwe", &cone.ruwe)),
                )
                .child(hint(text::CONE_CUTS_HINT)),
        )
        .children(error("cone-error", errors.as_ref()))
        .child(div().flex().child(write))
        .into_any_element()
}

fn adql_section(archive: &Archive) -> AnyElement {
    field()
        .child(label(text::ADQL))
        .child(hint(text::ADQL_HINT))
        .children(error("adql-error", archive.adql_error.as_ref()))
        .child(
            div()
                .debug_selector(|| "adql-input".into())
                .child(archive.adql.clone()),
        )
        .into_any_element()
}

fn limit_section(archive: &Archive) -> AnyElement {
    field()
        .child(label(text::LIMIT))
        .child(hint(text::limit_hint()))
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

    let now = cx.background_executor().now();
    let progress = archive.running.as_ref().map(|running| {
        let phase = match running.step {
            Step::Sending => text::SENDING,
            Step::Waiting(phase) => text::phase(phase),
            Step::Downloading => text::DOWNLOADING,
        };

        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(status(phase))
            .child(
                div()
                    .debug_selector(|| "query-progress".into())
                    .text_color(theme::neutral(11))
                    .child(running.detail(now)),
            )
    });

    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(12.0))
        .p(px(16.0))
        .border_t_1()
        .border_color(theme::neutral(4))
        .child(div().flex().child(action))
        .children(progress)
        .children(archive.outcome.as_ref().and_then(outcome).map(scrolled))
        .into_any_element()
}

fn scrolled(outcome: AnyElement) -> AnyElement {
    div()
        .id("query-outcome")
        .debug_selector(|| "query-outcome".into())
        .max_h(px(OUTCOME_HEIGHT))
        .min_h_0()
        .overflow_y_scroll()
        .child(outcome)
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
