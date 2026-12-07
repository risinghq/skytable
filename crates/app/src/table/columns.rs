use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, Role, SharedString, StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use skytable_core::table::{Stats, rounded};

use crate::document::Document;
use crate::{text, theme};

const UNIT: Pixels = px(64.0);
const NUMBER: Pixels = px(72.0);
const MISSING: Pixels = px(56.0);
const NAME: Pixels = px(96.0);

pub fn columns(doc: &Entity<Document>, cx: &App) -> AnyElement {
    let document = doc.read(cx);
    let count = document.data.table.columns().len();
    let selecting = !document.selection.is_empty();

    let header = line(
        cell(NAME, text::COLUMN).flex_1().min_w(NAME).text_left(),
        [
            cell(UNIT, text::UNIT).text_left(),
            cell(NUMBER, text::MIN),
            cell(NUMBER, text::MAX),
            cell(NUMBER, text::MEAN),
            cell(NUMBER, text::STD_DEV),
            cell(NUMBER, text::MEDIAN),
            cell(MISSING, text::MISSING_COUNT),
        ],
    )
    .h(theme::ROW)
    .bg(theme::neutral(2))
    .border_b_1()
    .border_color(theme::neutral(6))
    .font_weight(FontWeight::SEMIBOLD);

    let list = {
        let doc = doc.clone();

        uniform_list("column-list", count, move |range, _, cx| {
            let document = doc.read(cx);
            let table = &document.data.table;
            let selected = document.selected_stats.clone();

            range
                .map(|index| {
                    let column = &table.columns()[index];
                    let unit = column.unit.clone().unwrap_or_default();
                    let all = document.shown_stats(index);

                    let first = line(
                        cell(NAME, column.name.clone())
                            .flex_1()
                            .min_w(NAME)
                            .text_left()
                            .font_weight(FontWeight::SEMIBOLD),
                        figures(cell(UNIT, unit).text_left(), all),
                    )
                    .h(theme::ROW);

                    let second = selecting.then(|| {
                        let label = cell(NAME, text::SELECTED_ROWS)
                            .flex_1()
                            .min_w(NAME)
                            .text_left()
                            .pl(px(16.0))
                            .text_color(theme::accent());
                        let stats = selected.as_ref().and_then(|stats| stats.get(index));

                        match stats {
                            Some(stats) => line(label, figures(cell(UNIT, ""), stats)),
                            None => line(
                                label,
                                [cell(px(0.0), text::COMPUTING)
                                    .flex_1()
                                    .text_color(theme::neutral(11))],
                            ),
                        }
                        .h(theme::ROW)
                        .bg(theme::accent_soft())
                    });

                    div()
                        .id(("column-stats", index))
                        .role(Role::Row)
                        .aria_label(column.name.clone())
                        .aria_row_index(index + 1)
                        .w_full()
                        .flex()
                        .flex_col()
                        .border_b_1()
                        .border_color(theme::neutral(3))
                        .child(first)
                        .children(second)
                })
                .collect()
        })
        .flex_1()
    };

    div()
        .id("columns")
        .role(Role::Table)
        .aria_label(text::COLUMNS)
        .flex()
        .flex_col()
        .size_full()
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .overflow_hidden()
        .font_features(theme::tabular())
        .text_size(theme::TEXT_SMALL)
        .child(header)
        .child(list)
        .into_any_element()
}

fn figures(unit: Div, stats: &Stats) -> [Div; 7] {
    let number = |value: f64| rounded(value).unwrap_or_else(|| text::MISSING.into());

    [
        unit.text_color(theme::neutral(11)),
        cell(NUMBER, number(stats.min)),
        cell(NUMBER, number(stats.max)),
        cell(NUMBER, number(stats.mean)),
        cell(NUMBER, number(stats.std_dev)),
        cell(NUMBER, number(stats.median)),
        cell(MISSING, text::count(stats.missing)).when(stats.missing > 0, |cell| {
            cell.text_color(theme::warning_ink())
        }),
    ]
}

fn line<const N: usize>(name: Div, rest: [Div; N]) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .child(name)
        .children(rest)
}

fn cell(width: Pixels, content: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_right()
        .w(width)
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(content.into())
}
