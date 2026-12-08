use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use skytable_xmatch::Mode;

use super::{Chosen, Coordinate, Crossmatch, Operand, Outcome, Partner, Pick};
use crate::widgets::{button, checkbox, disabled, icon_button, primary_button, radio};
use crate::workspace::menu::{Entry, Field, Picker};
use crate::workspace::panel::{error, field, hint, label, panel_with_footer, section_heading};
use crate::workspace::{Side, Workspace};
use crate::{text, theme};

const INPUT_WIDTH: f32 = 120.0;

pub fn render(workspace: &Workspace, cx: &Context<Workspace>) -> impl IntoElement {
    let crossmatch = &workspace.crossmatch;

    let close = icon_button("close-crossmatch", "×", text::CLOSE_CROSSMATCH).on_click(cx.listener(
        |this, _, window, cx| {
            this.toggle_side(Side::Crossmatch, window, cx);
        },
    ));

    let (sections, footer) = match workspace.operands(cx) {
        Some([a, b]) => (
            vec![
                operand_section(workspace, Operand::A, a.as_ref(), cx),
                partner_section(workspace, b.as_ref(), cx),
                criterion_section(crossmatch, cx),
                result_section(crossmatch, cx),
            ],
            Some(run_section(crossmatch, cx)),
        ),
        None => (vec![unavailable(cx)], None),
    };

    panel_with_footer(
        "crossmatch",
        text::CROSSMATCH_TITLE,
        close,
        sections,
        footer,
    )
}

fn unavailable(cx: &Context<Workspace>) -> AnyElement {
    let reason = text::NO_TABLE;
    let run = disabled(
        primary_button("run-crossmatch", text::RUN_CROSSMATCH),
        reason,
    )
    .debug_selector(|| "run-crossmatch".into());
    let open = button("open-for-crossmatch", text::OPEN)
        .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .id("crossmatch-unavailable")
                .debug_selector(|| "crossmatch-unavailable".into())
                .role(Role::Status)
                .text_color(theme::neutral(11))
                .child(reason),
        )
        .child(div().flex().gap(px(8.0)).child(run).child(open))
        .into_any_element()
}

/// Table B: another open table, or a VizieR catalogue that CDS X-Match matches.
fn partner_section(
    workspace: &Workspace,
    chosen: Option<&Chosen>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let crossmatch = &workspace.crossmatch;

    let option = |id: &'static str, label: &'static str, partner: Partner| {
        radio(id, label, crossmatch.partner == partner)
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |this, _, _, cx| this.set_partner(partner, cx)))
    };
    let partners = div()
        .id("crossmatch-partner")
        .role(Role::RadioGroup)
        .aria_label(text::PARTNER)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(label(text::PARTNER))
        .child(option("partner-table", text::PARTNER_TABLE, Partner::Table))
        .child(option(
            "partner-vizier",
            text::PARTNER_VIZIER,
            Partner::Vizier,
        ));

    let source = match crossmatch.partner {
        Partner::Table => {
            let missing = chosen.is_none().then(|| hint(text::NO_TABLE_B));
            operand_fields(workspace, Operand::B, chosen, cx)
                .children(missing)
                .into_any_element()
        }
        Partner::Vizier => field()
            .child(label(text::CATALOGUE))
            .child(hint(text::CATALOGUE_HINT))
            .children(error(
                "catalogue-error",
                crossmatch.errors.catalogue.as_ref(),
            ))
            .child(
                div()
                    .debug_selector(|| "catalogue-input".into())
                    .child(crossmatch.catalogue.clone()),
            )
            .into_any_element(),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_heading("crossmatch-b", text::TABLE_B))
        .child(partners)
        .child(source)
        .into_any_element()
}

fn operand_section(
    workspace: &Workspace,
    operand: Operand,
    chosen: Option<&Chosen>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let (id, title) = match operand {
        Operand::A => ("crossmatch-a", text::TABLE_A),
        Operand::B => ("crossmatch-b", text::TABLE_B),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_heading(id, title))
        .child(operand_fields(workspace, operand, chosen, cx))
        .into_any_element()
}

/// The table picker and its two position column pickers.
fn operand_fields(
    workspace: &Workspace,
    operand: Operand,
    chosen: Option<&Chosen>,
    cx: &Context<Workspace>,
) -> gpui::Div {
    let crossmatch = &workspace.crossmatch;
    let title = match operand {
        Operand::A => text::TABLE_A,
        Operand::B => text::TABLE_B,
    };

    let tables = workspace
        .tables
        .iter()
        .map(|open| {
            let data = &open.doc.read(cx).data;

            Entry {
                name: data.name.clone().into(),
                detail: Some(text::rows(data.table.rows()).into()),
            }
        })
        .collect();
    let table = Picker {
        field: Field::Crossmatch(Pick::Table(operand)),
        label: text::TABLE,
        description: text::table_choice(title, chosen.map(|chosen| chosen.data.name.as_str())),
        entries: tables,
        current: chosen.map(|chosen| chosen.index),
        placeholder: text::CHOOSE_TABLE,
        error: crossmatch.errors.tables[operand.index()].clone(),
    };

    let columns = chosen.map(|chosen| {
        Coordinate::BOTH.map(|coordinate| {
            let label = match coordinate {
                Coordinate::Lon => text::LONGITUDE,
                Coordinate::Lat => text::LATITUDE,
            };
            let current = chosen.columns[coordinate.index()].as_ref().ok().copied();
            let description = match current {
                Some(index) => text::column_choice(label, &chosen.data.table.columns()[index].name),
                None => text::column_choice(label, text::CHOOSE_COLUMN),
            };

            Picker {
                field: Field::Crossmatch(Pick::Column(operand, coordinate)),
                label,
                description,
                entries: Entry::columns(&chosen.data.table),
                current,
                placeholder: text::CHOOSE_COLUMN,
                error: crossmatch.errors.columns[operand.index()][coordinate.index()].clone(),
            }
            .render(workspace, cx)
        })
    });

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(table.render(workspace, cx))
        .children(columns.into_iter().flatten())
}

fn criterion_section(crossmatch: &Crossmatch, cx: &Context<Workspace>) -> AnyElement {
    let radius = field()
        .child(label(text::RADIUS))
        .child(hint(text::RADIUS_HINT))
        .children(error("radius-error", crossmatch.errors.radius.as_ref()))
        .child(
            div()
                .debug_selector(|| "radius-input".into())
                .w(px(INPUT_WIDTH))
                .child(crossmatch.radius.clone()),
        );

    let option = |id: &'static str, label: &'static str, mode: Mode| {
        radio(id, label, crossmatch.mode == mode)
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |this, _, _, cx| this.set_crossmatch_mode(mode, cx)))
    };
    let modes = div()
        .id("crossmatch-mode")
        .role(Role::RadioGroup)
        .aria_label(text::MODE)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(label(text::MODE))
        .child(option("mode-best", text::MODE_BEST, Mode::Best))
        .child(option("mode-all", text::MODE_ALL, Mode::All))
        .child(option(
            "mode-unmatched",
            text::MODE_UNMATCHED,
            Mode::Unmatched,
        ))
        .child(hint(text::mode_hint(crossmatch.mode)));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_heading("crossmatch-criterion", text::CRITERION))
        .child(radius)
        .child(modes)
        .into_any_element()
}

fn result_section(crossmatch: &Crossmatch, cx: &Context<Workspace>) -> AnyElement {
    let section = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_heading("crossmatch-result", text::RESULT));

    if crossmatch.mode == Mode::Unmatched {
        return section
            .child(hint(text::UNMATCHED_RESULT))
            .into_any_element();
    }

    let prefix = field()
        .child(label(text::PREFIX))
        .child(hint_text(text::prefix_hint(
            crossmatch.prefix.read(cx).text().trim(),
        )))
        .children(error("prefix-error", crossmatch.errors.prefix.as_ref()))
        .child(
            div()
                .debug_selector(|| "prefix-input".into())
                .w(px(INPUT_WIDTH))
                .child(crossmatch.prefix.clone()),
        );

    let outer = checkbox("outer-join", text::OUTER, crossmatch.outer)
        .debug_selector(|| "outer-join".into())
        .on_click(cx.listener(|this, _, _, cx| this.toggle_outer(cx)));

    section
        .child(prefix)
        .child(
            div()
                .flex()
                .flex_col()
                .child(outer)
                .child(div().pl(px(28.0)).child(hint(text::OUTER_HINT))),
        )
        .into_any_element()
}

fn run_section(crossmatch: &Crossmatch, cx: &Context<Workspace>) -> AnyElement {
    let action = match &crossmatch.running {
        Some(_) => button("cancel-crossmatch", text::CANCEL_CROSSMATCH)
            .debug_selector(|| "cancel-crossmatch".into())
            .on_click(cx.listener(|this, _, _, cx| this.cancel_crossmatch(cx))),
        None => primary_button("run-crossmatch", text::RUN_CROSSMATCH)
            .debug_selector(|| "run-crossmatch".into())
            .on_click(cx.listener(|this, _, window, cx| this.run_crossmatch(window, cx))),
    };

    let progress = crossmatch
        .running
        .as_ref()
        .map(|_| status(text::CROSSMATCHING));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().flex().child(action))
        .children(progress)
        .children(crossmatch.outcome.as_ref().and_then(outcome))
        .into_any_element()
}

fn outcome(outcome: &Outcome) -> Option<AnyElement> {
    match outcome {
        Outcome::Opened {
            name,
            rows,
            mode,
            matches,
            mirror,
        } => {
            let mut message = format!(
                "{} {}",
                text::crossmatched(*mode, *matches),
                text::opened(name, *rows)
            );
            if let Some(host) = mirror {
                message = format!("{message} {}", text::mirrored(host));
            }

            Some(status(message))
        }
        Outcome::Failed(message) => {
            error("crossmatch-error", Some(message)).map(IntoElement::into_any_element)
        }
        Outcome::Cancelled => Some(status(text::CROSSMATCH_CANCELLED)),
    }
}

fn status(message: impl Into<SharedString>) -> AnyElement {
    div()
        .id("crossmatch-status")
        .debug_selector(|| "crossmatch-status".into())
        .role(Role::Status)
        .text_color(theme::neutral(11))
        .child(message.into())
        .into_any_element()
}

fn hint_text(content: String) -> impl IntoElement {
    div()
        .text_size(theme::TEXT_SMALL)
        .text_color(theme::neutral(11))
        .child(content)
}
