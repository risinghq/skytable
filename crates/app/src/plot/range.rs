use gpui::{
    AnyElement, App, AppContext, ClickEvent, Div, Entity, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    px,
};
use skytable_core::plot::Scale;
use skytable_core::table::rounded;

use super::{id, selector};
use crate::document::{Document, Pane, Which};
use crate::widgets::{TextInput, button};
use crate::{text, theme};

const DIGITS: i32 = 4;
const PLAIN: f64 = 1e9;
const MOST_DECIMALS: i32 = 12;

pub struct Ranges {
    ranges: Vec<Range>,
}

struct Range {
    pane: Pane,
    which: Which,
    low: Entity<TextInput>,
    high: Entity<TextInput>,
    shown: Option<(f64, f64)>,
    error: Option<&'static str>,
}

impl Ranges {
    pub fn new(panes: &[Pane], cx: &mut App) -> Self {
        let axes = |pane: Pane| match pane {
            Pane::Plot(_) => vec![Which::X, Which::Y],
            Pane::Histogram => vec![Which::X],
        };

        let ranges = panes
            .iter()
            .flat_map(|&pane| axes(pane).into_iter().map(move |which| (pane, which)))
            .map(|(pane, which)| Range {
                pane,
                which,
                low: cx.new(|cx| {
                    TextInput::new(text::range_bound(text::LOWEST, which), cx).labelled()
                }),
                high: cx.new(|cx| {
                    TextInput::new(text::range_bound(text::HIGHEST, which), cx).labelled()
                }),
                shown: None,
                error: None,
            })
            .collect();

        Self { ranges }
    }

    pub fn inputs(&self) -> Vec<(usize, Entity<TextInput>)> {
        self.ranges
            .iter()
            .enumerate()
            .flat_map(|(slot, range)| [(slot, range.low.clone()), (slot, range.high.clone())])
            .collect()
    }

    pub fn forget(&mut self) {
        for range in &mut self.ranges {
            range.shown = None;
            range.error = None;
        }
    }

    pub fn sync(&mut self, doc: &Entity<Document>, cx: &mut App) {
        for range in &mut self.ranges {
            let Some(scale) = scale(doc.read(cx), range.pane, range.which) else {
                continue;
            };
            let bounds = (scale.low(), scale.high());
            if range.shown == Some(bounds) {
                continue;
            }

            let span = bounds.1 - bounds.0;
            range.shown = Some(bounds);
            range.error = None;

            for (input, value) in [(&range.low, bounds.0), (&range.high, bounds.1)] {
                input.update(cx, |input, cx| {
                    input.set_text(&shown(value, span), cx);
                    input.set_error(None, None, cx);
                });
            }
        }
    }

    pub fn apply(&mut self, slot: usize, doc: &Entity<Document>, cx: &mut App) {
        let Some(range) = self.ranges.get_mut(slot) else {
            return;
        };

        let exact = |typed: &str, bound: Option<f64>| match (range.shown, bound) {
            (Some((low, high)), Some(bound)) if typed == shown(bound, high - low) => Some(bound),
            _ => parsed(typed),
        };
        let low = exact(range.low.read(cx).text(), range.shown.map(|(low, _)| low));
        let high = exact(
            range.high.read(cx).text(),
            range.shown.map(|(_, high)| high),
        );

        let (error, wrong) = match (low, high) {
            (None, _) => (Some(text::RANGE_NOT_NUMBER), Some(&range.low)),
            (_, None) => (Some(text::RANGE_NOT_NUMBER), Some(&range.high)),
            (Some(low), Some(high)) if low >= high => (Some(text::RANGE_ORDER), Some(&range.low)),
            _ => (None, None),
        };

        range.error = error;
        for input in [&range.low, &range.high] {
            let marked = wrong.is_some_and(|wrong| wrong == input);
            input.update(cx, |input, cx| {
                input.set_error(
                    marked.then(|| SharedString::from(error.unwrap_or_default())),
                    None,
                    cx,
                );
            });
        }

        if let (None, Some(low), Some(high)) = (error, low, high) {
            let (pane, which) = (range.pane, range.which);

            range.shown = None;
            doc.update(cx, |document, cx| {
                document.set_range(pane, which, (low, high), cx)
            });
        }
    }

    pub fn render(&self, pane: Pane) -> AnyElement {
        let rows = self.ranges.iter().filter(|range| range.pane == pane);

        let mut errors = Vec::new();
        let mut list = div().flex().flex_col().gap(px(4.0)).child(
            div()
                .flex()
                .gap(px(8.0))
                .text_size(theme::TEXT_SMALL)
                .text_color(theme::neutral(11))
                .child(div().w(px(16.0)))
                .child(div().flex_1().child(text::MIN))
                .child(div().flex_1().child(text::MAX)),
        );

        for range in rows {
            if let Some(error) = range.error {
                errors.push((range.which, error));
            }

            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(16.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(text::axis_letter(range.which)),
                    )
                    .child(field(&range.low, true, range))
                    .child(field(&range.high, false, range)),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(theme::TEXT_SMALL)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::neutral(11))
                    .child(text::AXIS_RANGE),
            )
            .child(list)
            .children(errors.into_iter().map(|(which, error)| {
                let name = match which {
                    Which::X => "range-error-x",
                    Which::Y => "range-error-y",
                };

                div()
                    .id(id(name, pane))
                    .debug_selector(move || selector(name, pane))
                    .role(Role::Alert)
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::danger_ink())
                    .child(text::range_error(which, error))
            }))
            .child(
                div()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::neutral(11))
                    .child(text::RANGE_HINT),
            )
            .into_any_element()
    }
}

pub fn autoscale(doc: &Entity<Document>, pane: Pane) -> Stateful<Div> {
    let doc = doc.clone();

    button(id("autoscale", pane), text::AUTOSCALE)
        .debug_selector(move || selector("autoscale", pane))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| document.autoscale(pane, cx));
        })
}

fn field(input: &Entity<TextInput>, low: bool, range: &Range) -> impl IntoElement {
    let name = match (low, range.which) {
        (true, Which::X) => "range-low-x",
        (true, Which::Y) => "range-low-y",
        (false, Which::X) => "range-high-x",
        (false, Which::Y) => "range-high-y",
    };
    let pane = range.pane;

    div()
        .debug_selector(move || selector(name, pane))
        .flex_1()
        .min_w_0()
        .child(input.clone())
}

fn scale(document: &Document, pane: Pane, which: Which) -> Option<Scale> {
    match (pane, which) {
        (Pane::Plot(index), Which::X) => Some(document.plots.get(index)?.view.x),
        (Pane::Plot(index), Which::Y) => Some(document.plots.get(index)?.view.y),
        (Pane::Histogram, Which::X) => Some(document.histogram.as_ref()?.view),
        (Pane::Histogram, Which::Y) => None,
    }
}

fn parsed(typed: &str) -> Option<f64> {
    let typed = typed.trim().replace(',', ".").replace('−', "-");

    typed.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn shown(value: f64, span: f64) -> String {
    if span <= 0.0 || !span.is_finite() || value.abs() >= PLAIN {
        return rounded(value).unwrap_or_default();
    }

    let decimals = (DIGITS - 1 - span.log10().floor() as i32).clamp(0, MOST_DECIMALS) as usize;
    let written = format!("{value:.decimals$}");
    let trimmed = if written.contains('.') {
        written.trim_end_matches('0').trim_end_matches('.')
    } else {
        &written
    };

    match trimmed {
        "-0" => "0".into(),
        other => other.into(),
    }
}
