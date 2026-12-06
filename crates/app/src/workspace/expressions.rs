use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};
use skytable_expr::Type;

use super::Workspace;
use super::panel::{error, hint, label, panel};
use crate::document::{Calculated, Dataset, Document, Problem};
use crate::widgets::{ExpressionField, Submit, TextInput, button, checkbox, disabled, icon_button};
use crate::{text, theme};

pub struct Expressions {
    pub open: bool,
    filter: Entity<ExpressionField>,
    pub(super) filter_error: Option<String>,
    name: Entity<TextInput>,
    unit: Entity<TextInput>,
    expression: Entity<ExpressionField>,
    editing: Option<usize>,
    name_error: Option<String>,
    expression_error: Option<String>,
    list_error: Option<String>,
    synced: Option<(Arc<Dataset>, usize)>,
}

impl Expressions {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> (Self, Vec<Subscription>) {
        let filter = cx.new(|cx| ExpressionField::new("filter", text::CONDITION, window, cx));
        let name = cx.new(|cx| TextInput::new(text::COLUMN_NAME, cx).labelled());
        let unit = cx.new(|cx| TextInput::new(text::COLUMN_UNIT, cx).labelled());
        let expression =
            cx.new(|cx| ExpressionField::new("expression", text::COLUMN_EXPRESSION, window, cx));

        let subscriptions = vec![
            cx.subscribe(&filter, |this: &mut Workspace, _, _: &Submit, cx| {
                this.apply_filter(cx);
            }),
            cx.subscribe(&name, |this: &mut Workspace, _, _: &Submit, cx| {
                this.submit_column(cx);
            }),
            cx.subscribe(&unit, |this: &mut Workspace, _, _: &Submit, cx| {
                this.submit_column(cx);
            }),
            cx.subscribe(&expression, |this: &mut Workspace, _, _: &Submit, cx| {
                this.submit_column(cx);
            }),
        ];

        let expressions = Self {
            open: false,
            filter,
            filter_error: None,
            name,
            unit,
            expression,
            editing: None,
            name_error: None,
            expression_error: None,
            list_error: None,
            synced: None,
        };

        (expressions, subscriptions)
    }
}

impl Workspace {
    pub(super) fn toggle_expressions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.expressions.open = !self.expressions.open;
        self.settings = false;
        self.menu = None;

        if self.expressions.open {
            let focus = self.expressions.filter.read(cx).focus_handle(cx);
            focus.focus(window, cx);
        }

        cx.notify();
    }

    pub(super) fn reset_expressions(&mut self, cx: &mut Context<Self>) {
        let filter = self
            .document()
            .map(|doc| doc.read(cx).filter.text.clone())
            .unwrap_or_default();

        let expressions = &mut self.expressions;
        expressions.filter_error = None;
        expressions.list_error = None;
        expressions.filter.update(cx, |field, cx| {
            field.set_text(&filter, cx);
            field.set_error(None, cx);
        });

        self.clear_form(cx);
    }

    pub(super) fn sync_names(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.document() else {
            return;
        };

        let document = doc.read(cx);
        let data = document.data.clone();
        let defined = self
            .expressions
            .editing
            .unwrap_or(document.calculated.len());
        let offered = (data.base + defined).min(data.table.columns().len());

        let current = self.expressions.synced.as_ref();
        if current.is_some_and(|(synced, count)| Arc::ptr_eq(synced, &data) && *count == offered) {
            return;
        }

        let names: Vec<SharedString> = data
            .table
            .columns()
            .iter()
            .map(|column| SharedString::from(column.name.clone()))
            .collect();

        self.expressions
            .filter
            .update(cx, |field, cx| field.set_names(names.clone(), cx));
        self.expressions.expression.update(cx, |field, cx| {
            field.set_names(names[..offered].to_vec(), cx);
        });
        self.expressions.synced = Some((data, offered));
    }

    fn apply_filter(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let typed = self.expressions.filter.read(cx).text(cx);
        let applied = doc.update(cx, |document, cx| document.set_filter(&typed, cx));

        let shown = applied.err().map(|problem| {
            let message = text::problem(&typed, &problem, Type::Condition);
            (message, span(&problem))
        });
        self.expressions.filter_error = shown.as_ref().map(|(message, _)| message.clone());
        self.expressions.filter.update(cx, |field, cx| {
            field.set_error(shown.map(|(message, span)| (message.into(), span)), cx);
        });

        cx.notify();
    }

    fn set_filter_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if let Some(doc) = self.document() {
            doc.update(cx, |document, cx| document.set_filter_active(active, cx));
        }
    }

    fn submit_column(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let expressions = &self.expressions;
        let unit = expressions.unit.read(cx).text().trim().to_string();
        let definition = Calculated {
            name: expressions.name.read(cx).text().trim().to_string(),
            unit: (!unit.is_empty()).then_some(unit),
            text: expressions.expression.read(cx).text(cx).trim().to_string(),
        };
        let typed = definition.text.clone();
        let editing = expressions.editing;

        let changed = doc.update(cx, |document, cx| match editing {
            Some(index) => document.edit_column(index, definition, cx),
            None => document.add_column(definition, cx),
        });

        let Err(problem) = changed else {
            self.clear_form(cx);
            return;
        };

        let message = text::problem(&typed, &problem, Type::Number);
        let named = matches!(problem, Problem::EmptyName | Problem::TakenName(_));
        let expressions = &mut self.expressions;

        if named {
            expressions.name_error = Some(message.clone());
            expressions.name.update(cx, |input, cx| {
                input.set_error(Some(message.into()), None, cx);
            });
        } else {
            expressions.expression_error = Some(message.clone());
            expressions.expression.update(cx, |field, cx| {
                field.set_error(Some((message.into(), span(&problem))), cx);
            });
        }

        cx.notify();
    }

    fn edit_column(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(definition) = self
            .document()
            .and_then(|doc| doc.read(cx).calculated.get(index).cloned())
        else {
            return;
        };

        self.clear_form(cx);
        self.expressions.editing = Some(index);

        let expressions = &self.expressions;
        expressions
            .name
            .update(cx, |input, cx| input.set_text(&definition.name, cx));
        expressions.unit.update(cx, |input, cx| {
            input.set_text(definition.unit.as_deref().unwrap_or_default(), cx);
        });
        expressions
            .expression
            .update(cx, |field, cx| field.set_text(&definition.text, cx));

        let focus = expressions.name.read(cx).focus_handle(cx);
        focus.focus(window, cx);

        self.sync_names(cx);
    }

    fn delete_column(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let deleted = doc.update(cx, |document, cx| document.delete_column(index, cx));

        if let Err(problem) = deleted {
            self.expressions.list_error = Some(text::problem("", &problem, Type::Number));
            cx.notify();
            return;
        }

        self.expressions.list_error = None;
        match self.expressions.editing {
            Some(editing) if editing == index => self.clear_form(cx),
            Some(editing) if editing > index => self.expressions.editing = Some(editing - 1),
            _ => {}
        }

        self.sync_names(cx);
        cx.notify();
    }

    fn clear_form(&mut self, cx: &mut Context<Self>) {
        let expressions = &mut self.expressions;
        expressions.editing = None;
        expressions.name_error = None;
        expressions.expression_error = None;

        expressions.name.update(cx, |input, cx| {
            input.clear(cx);
            input.set_error(None, None, cx);
        });
        expressions.unit.update(cx, |input, cx| input.clear(cx));
        expressions.expression.update(cx, |field, cx| {
            field.set_text("", cx);
            field.set_error(None, cx);
        });

        self.sync_names(cx);
        cx.notify();
    }
}

fn span(problem: &Problem) -> Option<std::ops::Range<usize>> {
    match problem {
        Problem::Expression(error) => Some(error.span.clone()),
        _ => None,
    }
}

pub fn render(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let close = icon_button("close-expressions", "×", text::CLOSE_EXPRESSIONS)
        .on_click(cx.listener(|this, _, window, cx| this.toggle_expressions(window, cx)));

    let sections = vec![
        filter_section(workspace, doc, cx),
        columns_section(workspace, doc, cx),
    ];

    panel("expressions", text::EXPRESSIONS, close, sections)
}

fn filter_section(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let expressions = &workspace.expressions;
    let document = doc.read(cx);
    let filter = &document.filter;
    let active = filter.active;

    let apply = button("apply-filter", text::APPLY_FILTER)
        .debug_selector(|| "apply-filter".into())
        .on_click(cx.listener(|this, _, _, cx| this.apply_filter(cx)));

    let toggle = checkbox("filter-active", text::FILTER_ON, active)
        .debug_selector(|| "filter-active".into());
    let toggle = if filter.text.is_empty() {
        disabled(toggle, text::FILTER_OFF_HINT)
    } else {
        toggle.on_click(cx.listener(move |this, _, _, cx| this.set_filter_active(!active, cx)))
    };

    let status = match (&filter.passed, filter.pending) {
        (_, true) => Some(text::FILTERING.to_string()),
        (Some(passed), false) => Some(text::passing(passed.count(), document.total())),
        (None, false) => None,
    };

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(section_heading("filter-heading", text::FILTER))
        .child(
            field()
                .child(label(text::CONDITION))
                .child(hint(text::FILTER_HINT))
                .children(error("filter-error", expressions.filter_error.as_ref()))
                .child(
                    div()
                        .debug_selector(|| "filter-input".into())
                        .child(expressions.filter.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(apply)
                .child(toggle),
        )
        .children(status.map(|status| {
            div()
                .id("filter-status")
                .role(Role::Status)
                .font_features(theme::tabular())
                .text_color(theme::neutral(11))
                .child(status)
        }))
        .into_any_element()
}

fn columns_section(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let expressions = &workspace.expressions;
    let document = doc.read(cx);
    let deriving = document.deriving;
    let editing = expressions
        .editing
        .and_then(|index| document.calculated.get(index));

    let items: Vec<AnyElement> = document
        .calculated
        .iter()
        .enumerate()
        .map(|(index, definition)| item(index, definition, cx))
        .collect();
    let list = if items.is_empty() {
        hint(text::NO_CALCULATED).into_any_element()
    } else {
        div()
            .id("calculated-list")
            .role(Role::List)
            .aria_label(text::CALCULATED)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(items)
            .into_any_element()
    };

    let submit = match editing {
        Some(_) => button("save-column", text::SAVE_COLUMN),
        None => button("add-column", text::ADD_COLUMN),
    }
    .debug_selector(|| "submit-column".into());
    let submit = if deriving {
        disabled(submit, text::CALCULATING)
    } else {
        submit.on_click(cx.listener(|this, _, _, cx| this.submit_column(cx)))
    };

    let form_title = match editing {
        Some(definition) => text::editing(&definition.name),
        None => text::NEW_COLUMN.to_string(),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(section_heading("calculated-heading", text::CALCULATED))
        .children(error("calculated-error", expressions.list_error.as_ref()))
        .child(list)
        .child(
            div()
                .id("column-form-title")
                .role(Role::Heading)
                .aria_level(3)
                .mt(px(8.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(form_title),
        )
        .child(
            field()
                .child(label(text::COLUMN_NAME))
                .children(error("name-error", expressions.name_error.as_ref()))
                .child(
                    div()
                        .debug_selector(|| "column-name".into())
                        .child(expressions.name.clone()),
                ),
        )
        .child(
            field().child(label(text::COLUMN_UNIT)).child(
                div()
                    .debug_selector(|| "column-unit".into())
                    .child(expressions.unit.clone()),
            ),
        )
        .child(
            field()
                .child(label(text::COLUMN_EXPRESSION))
                .child(hint(text::COLUMN_HINT))
                .children(error(
                    "expression-error",
                    expressions.expression_error.as_ref(),
                ))
                .child(
                    div()
                        .debug_selector(|| "column-expression".into())
                        .child(expressions.expression.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(submit)
                .when(editing.is_some(), |row| {
                    row.child(
                        button("cancel-edit", text::CANCEL_EDIT)
                            .on_click(cx.listener(|this, _, _, cx| this.clear_form(cx))),
                    )
                })
                .when(deriving, |row| {
                    row.child(
                        div()
                            .id("calculating")
                            .role(Role::Status)
                            .text_color(theme::neutral(11))
                            .child(text::CALCULATING),
                    )
                }),
        )
        .into_any_element()
}

fn item(index: usize, definition: &Calculated, cx: &Context<Workspace>) -> AnyElement {
    let title = match &definition.unit {
        Some(unit) => format!("{} ({unit})", definition.name),
        None => definition.name.clone(),
    };

    div()
        .id(("calculated", index))
        .role(Role::ListItem)
        .aria_label(title.clone())
        .flex()
        .items_center()
        .gap(px(8.0))
        .py(px(4.0))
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
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::neutral(11))
                        .child(definition.text.clone()),
                ),
        )
        .child(
            button(("edit-column", index), text::EDIT)
                .aria_label(text::edit_column(&definition.name))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_column(index, window, cx);
                })),
        )
        .child(
            icon_button(
                ("delete-column", index),
                "×",
                text::delete_column(&definition.name),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.delete_column(index, cx))),
        )
        .into_any_element()
}

fn section_heading(id: &'static str, title: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .aria_level(2)
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

fn field() -> gpui::Div {
    div().flex().flex_col().gap(px(4.0))
}
