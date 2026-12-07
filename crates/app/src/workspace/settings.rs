use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, StatefulInteractiveElement, Styled, Window, div, px,
};
use skytable_core::plot::{Diagram, Projection, diagram};
use skytable_core::table::Table;

use super::Workspace;
use super::menu::{Entry, Field, Picker};
use super::panel::{hint, label, panel};

use crate::document::{BINS, Document, Pane, Which};
use crate::widgets::{button, checkbox, icon_button, radio};
use crate::{plot, text, theme};

pub fn render(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let document = doc.read(cx);
    let count = document.plots.len();
    let histogram = document.histogram.is_some();

    let mut sections: Vec<AnyElement> = (0..count)
        .map(|plot| section(workspace, doc, plot, cx))
        .collect();
    if histogram {
        sections.push(histogram_section(workspace, doc, cx));
    }

    let close = icon_button("close-settings", "×", text::CLOSE_SETTINGS).on_click(cx.listener(
        |this, _, window, cx| {
            this.side = None;
            this.close_menu(window, cx);
            cx.notify();
        },
    ));

    panel("settings", text::PLOT_SETTINGS, close, sections)
}

fn section(
    workspace: &Workspace,
    doc: &Entity<Document>,
    plot: usize,
    cx: &Context<Workspace>,
) -> AnyElement {
    let (data, axes) = {
        let document = doc.read(cx);
        (document.data.clone(), document.plots[plot].axes)
    };
    let title = text::plot_title(&data.table, axes);

    let axis = |which: Which| {
        let (label, setting) = match which {
            Which::X => (text::AXIS_X, axes.x),
            Which::Y => (text::AXIS_Y, axes.y),
        };
        let field = Field::Axis(plot, which);

        let invert = {
            let doc = doc.clone();

            checkbox(
                ("invert", field.index()),
                text::invert(label),
                setting.inverted,
            )
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.invert(plot, which, cx));
            })
        };

        column_picker(&data.table, field, label, setting.column)
            .render(workspace, cx)
            .child(invert)
    };

    let projections = {
        let columns = &data.table.columns();
        let sky = diagram(&columns[axes.x.column], &columns[axes.y.column]) == Diagram::Sky;
        let chosen = doc.read(cx).plots[plot].projection;

        sky.then(|| {
            let options = Projection::ALL.into_iter().map(|projection| {
                let name = text::projection(projection);
                let doc = doc.clone();

                radio(
                    (
                        "projection",
                        plot * Projection::ALL.len() + projection as usize,
                    ),
                    name,
                    chosen == projection,
                )
                .debug_selector(move || format!("projection-{plot}-{name}"))
                .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    doc.update(cx, |document, cx| {
                        document.set_projection(plot, projection, cx)
                    });
                })
            });

            div()
                .id(("projections", plot))
                .role(Role::RadioGroup)
                .aria_label(text::PROJECTION)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(label(text::PROJECTION))
                .child(hint(text::PROJECTION_HINT))
                .child(div().flex().flex_wrap().gap(px(16.0)).children(options))
        })
    };

    let restore = {
        let doc = doc.clone();

        button(("restore-axes", plot), text::RESTORE_AXES).on_click(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.restore_axes(plot, cx));
            },
        )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(heading(
            ("settings-plot", plot),
            text::plot_name(plot),
            title,
        ))
        .child(axis(Which::X))
        .child(axis(Which::Y))
        .children(projections)
        .child(workspace.ranges.render(Pane::Plot(plot)))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(plot::autoscale(doc, Pane::Plot(plot)))
                .child(restore),
        )
        .into_any_element()
}

fn histogram_section(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let document = doc.read(cx);
    let data = document.data.clone();
    let Some(state) = document.histogram.as_ref() else {
        return div().into_any_element();
    };
    let (column, bins, log) = (state.column, state.bins, state.log);
    let (normal, fit) = (state.normal, state.fit);
    let fitted = state.current().map(|binned| binned.fit);
    let selecting = document
        .layers
        .iter()
        .any(|layer| layer.ink == theme::Ink::Selection);
    let title = text::histogram_title(&data.table.columns()[column].name);

    let step = |by: isize| {
        let doc = doc.clone();

        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| document.step_bins(by, cx));
        }
    };
    let stepper = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(label(text::BINS))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(icon_button("fewer-bins", "−", text::FEWER_BINS).on_click(step(-1)))
                .child(
                    div()
                        .id("bins")
                        .role(Role::SpinButton)
                        .aria_label(text::BINS)
                        .aria_numeric_value(bins as f64)
                        .aria_min_numeric_value(BINS[0] as f64)
                        .aria_max_numeric_value(BINS[BINS.len() - 1] as f64)
                        .min_w(px(40.0))
                        .flex()
                        .justify_center()
                        .font_features(theme::tabular())
                        .child(bins.to_string()),
                )
                .child(icon_button("more-bins", "+", text::MORE_BINS).on_click(step(1))),
        );

    let logarithmic = {
        let doc = doc.clone();

        checkbox("log-counts", text::LOG_COUNTS, log).on_click(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.set_log(!log, cx));
            },
        )
    };

    let normalise = {
        let doc = doc.clone();

        checkbox("normalise", text::NORMALISE, normal)
            .debug_selector(|| "normalise".into())
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.set_normal(!normal, cx));
            })
    };

    let gaussian = {
        let doc = doc.clone();

        checkbox("gaussian-fit", text::FIT, fit)
            .debug_selector(|| "gaussian-fit".into())
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.set_fit(!fit, cx));
            })
    };

    let readout = fit.then(|| {
        let method = if selecting {
            text::FIT_METHOD_SELECTED
        } else {
            text::FIT_METHOD
        };
        let result = match fitted {
            Some(Some(curve)) => text::fit_summary(curve.mean, curve.sigma),
            Some(None) => text::NO_FIT.into(),
            None => text::COMPUTING.into(),
        };

        div()
            .id("fit-result")
            .debug_selector(|| "fit-result".into())
            .role(Role::Status)
            .flex()
            .flex_col()
            .text_size(theme::TEXT_SMALL)
            .child(div().text_color(theme::fit_ink()).child(result))
            .child(div().text_color(theme::neutral(11)).child(method))
    });

    let restore = {
        let doc = doc.clone();

        button("restore-histogram", text::RESTORE_HISTOGRAM).on_click(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.restore_histogram(cx));
            },
        )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(heading("settings-histogram", text::HISTOGRAM.into(), title))
        .child(
            column_picker(&data.table, Field::Histogram, text::COLUMN, column)
                .render(workspace, cx),
        )
        .child(stepper)
        .child(logarithmic)
        .child(normalise)
        .child(gaussian)
        .children(readout)
        .child(workspace.ranges.render(Pane::Histogram))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(plot::autoscale(doc, Pane::Histogram))
                .child(restore),
        )
        .into_any_element()
}

fn heading(id: impl Into<gpui::ElementId>, name: String, title: String) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .flex()
        .flex_col()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
        .child(
            div()
                .text_size(theme::TEXT_SMALL)
                .text_color(theme::neutral(11))
                .child(title),
        )
}

fn column_picker(table: &Table, field: Field, label: &'static str, current: usize) -> Picker {
    let column = &table.columns()[current].name;

    Picker {
        field,
        label,
        description: text::column_choice(label, column),
        entries: Entry::columns(table),
        current: Some(current),
        placeholder: text::CHOOSE_COLUMN,
        error: None,
    }
}
