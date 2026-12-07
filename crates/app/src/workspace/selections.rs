use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};

use super::Workspace;
use super::menu::{Entry, Field, Picker};
use super::sidebar::{heading, item, note};
use crate::document::{Combine, Document, Saved};
use crate::theme::Ink;
use crate::widgets::{button, disabled, icon_button, primary_button, tooltip};
use crate::{text, theme};

const OPERANDS: [&str; 2] = [text::FIRST_OPERAND, text::SECOND_OPERAND];

impl Workspace {
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let name = self.name.read(cx).text().to_string();
        doc.update(cx, |document, cx| document.save(&name, cx));
        self.name.update(cx, |name, cx| name.clear(cx));
    }

    fn combine(&mut self, combine: Combine, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let name = self.name.read(cx).text().to_string();
        let kept = doc.update(cx, |document, cx| document.combine(combine, &name, cx));
        if kept {
            self.name.update(cx, |name, cx| name.clear(cx));
        }
    }

    pub(super) fn choose_operand(&mut self, slot: usize, index: usize, cx: &mut Context<Self>) {
        if let Some(doc) = self.document() {
            doc.update(cx, |document, cx| document.set_operand(slot, index, cx));
        }
    }
}

pub fn render(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let document = doc.read(cx);
    let filtered = document.filter.shown().is_some();

    let save = primary_button("save-selection", text::SAVE_SELECTION);
    let save = if document.selection.is_empty() {
        disabled(save, text::SAVE_DISABLED).tooltip(tooltip(text::SAVE_DISABLED))
    } else {
        save.on_click(cx.listener(|this, _, _, cx| this.save(cx)))
    };

    let picked = document.picked_saved().map(|saved| saved.name.clone());
    let saved = document.saved.iter().enumerate().map(|(index, saved)| {
        let active = picked.as_deref() == Some(saved.name.as_str());

        saved_row(doc, index, saved, document.filtered_rows(), active)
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
        .map(|list| {
            if document.saved.is_empty() {
                list.child(note(text::NO_SELECTIONS))
            } else {
                list.child(note(if filtered {
                    text::COUNTED_OVER_FILTERED
                } else {
                    text::COUNTED_OVER_ALL
                }))
            }
        })
        .children(saved)
        .when(!document.saved.is_empty(), |list| {
            list.child(combine(workspace, document, cx))
        })
}

fn saved_row(
    doc: &Entity<Document>,
    index: usize,
    saved: &Saved,
    total: usize,
    active: bool,
) -> impl IntoElement {
    let on = |act: fn(&mut Document, usize, &mut Context<Document>)| {
        let doc = doc.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            doc.update(cx, |document, cx| act(document, index, cx));
        }
    };

    let select = item(
        ("saved", index),
        saved.name.clone(),
        text::selected(saved.shown.count(), total),
        active,
    )
    .aria_description(text::restore_selection(&saved.name))
    .tooltip(tooltip(text::restore_selection(&saved.name)))
    .on_click(on(|document, index, cx| document.restore(index, cx)));

    let remove = icon_button(
        ("delete-saved", index),
        "×",
        text::delete_selection(&saved.name),
    )
    .on_click(on(|document, index, cx| document.delete(index, cx)));

    let show = swatch(
        ("visible-saved", index),
        text::show_selection(&saved.name),
        Ink::Saved(saved.colour),
        saved.visible,
    )
    .on_click(on(|document, index, cx| document.toggle_visible(index, cx)));

    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(show.debug_selector(move || format!("visible-saved-{index}")))
        .child(
            select
                .flex_1()
                .min_w_0()
                .debug_selector(move || format!("saved-{index}")),
        )
        .child(remove.debug_selector(move || format!("delete-saved-{index}")))
}

fn swatch(
    id: impl Into<gpui::ElementId>,
    label: String,
    ink: Ink,
    checked: bool,
) -> gpui::Stateful<gpui::Div> {
    let colour = ink.solid();
    let toggled = if checked {
        Toggled::True
    } else {
        Toggled::False
    };

    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(toggled)
        .focusable()
        .tab_stop(true)
        .tooltip(tooltip(label))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme::CONTROL)
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .hover(|style| style.bg(theme::neutral(3)))
        .focus_visible(|style| style.border_color(theme::accent()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.0))
                .rounded(px(4.0))
                .border_2()
                .border_color(colour)
                .text_size(theme::TEXT_SMALL)
                .text_color(theme::on_accent())
                .when(checked, |mark| mark.bg(colour).child("✓")),
        )
}

fn combine(
    workspace: &Workspace,
    document: &Document,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let operands = document.operands();
    let entries = || {
        document
            .saved
            .iter()
            .map(|saved| Entry {
                name: saved.name.clone().into(),
                detail: None,
            })
            .collect()
    };

    let pickers = OPERANDS.iter().enumerate().map(|(slot, &operand)| {
        let current = operands[slot];
        let name = current.map(|index| document.saved[index].name.as_str());

        Picker {
            field: Field::Combine(slot),
            label: operand,
            description: text::operand_choice(operand, name),
            entries: entries(),
            current,
            placeholder: text::CHOOSE_SELECTION,
            error: None,
        }
        .render(workspace, cx)
    });

    let actions = Combine::ALL.map(|combine| {
        let (id, label, hint) = match combine {
            Combine::Union => ("combine-union", text::UNION, text::UNION_HINT),
            Combine::Intersection => (
                "combine-intersection",
                text::INTERSECTION,
                text::INTERSECTION_HINT,
            ),
            Combine::Difference => (
                "combine-difference",
                text::DIFFERENCE,
                text::DIFFERENCE_HINT,
            ),
            Combine::Invert => ("combine-invert", text::INVERT, text::INVERT_HINT),
        };
        let ready = operands.iter().flatten().count() >= combine.operands();
        let action = button(id, label).debug_selector(move || id.into());

        if ready {
            action
                .aria_description(hint)
                .tooltip(tooltip(hint))
                .on_click(cx.listener(move |this, _, _, cx| this.combine(combine, cx)))
        } else {
            let reason = match combine {
                Combine::Invert => text::INVERT_DISABLED,
                _ => text::COMBINE_DISABLED,
            };
            disabled(action, reason).tooltip(tooltip(reason))
        }
    });

    div()
        .id("combine")
        .role(Role::Group)
        .aria_label(text::COMBINE)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .pt(px(12.0))
        .child(heading(text::COMBINE))
        .children(pickers)
        .child(div().flex().flex_wrap().gap(px(4.0)).children(actions))
}
