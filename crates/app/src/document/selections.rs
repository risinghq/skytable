use std::sync::Arc;

use gpui::Context;
use skytable_core::select::Selection;

use super::Document;
use crate::text;
use crate::theme::{Ink, SAVED_COLOURS};

pub struct Saved {
    pub name: String,
    pub selection: Arc<Selection>,
    pub shown: Arc<Selection>,
    pub colour: usize,
    pub visible: bool,
}

#[derive(Clone)]
pub struct Layer {
    pub name: String,
    pub ink: Ink,
    pub rows: Arc<Selection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combine {
    Union,
    Intersection,
    Difference,
    Invert,
}

impl Combine {
    pub const ALL: [Combine; 4] = [
        Combine::Union,
        Combine::Intersection,
        Combine::Difference,
        Combine::Invert,
    ];

    pub fn operands(self) -> usize {
        match self {
            Combine::Invert => 1,
            Combine::Union | Combine::Intersection | Combine::Difference => 2,
        }
    }
}

impl Document {
    pub fn save(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.selection.is_empty() {
            return;
        }

        let name = match name.trim() {
            "" => text::selection_name(self.saved.len() + 1),
            name => name.to_string(),
        };

        self.keep(name, self.selection.clone(), cx);
    }

    pub fn restore(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(saved) = self.saved.get(index) {
            let selection = saved.selection.clone();
            self.select_request += 1;
            self.set_selection(selection, cx);
        }
    }

    pub fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.saved.len() {
            return;
        }

        self.saved.remove(index);
        for operand in &mut self.operands {
            *operand = match *operand {
                Some(chosen) if chosen == index => None,
                Some(chosen) if chosen > index => Some(chosen - 1),
                kept => kept,
            };
        }

        self.relayer(cx);
    }

    pub fn picked_saved(&self) -> Option<&Saved> {
        if self.picked.is_empty() {
            return None;
        }

        self.saved.iter().find(|saved| {
            Arc::ptr_eq(&saved.selection, &self.picked) || *saved.selection == *self.picked
        })
    }

    pub fn toggle_visible(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(saved) = self.saved.get_mut(index) else {
            return;
        };

        saved.visible = !saved.visible;
        self.relayer(cx);
    }

    pub fn operands(&self) -> [Option<usize>; 2] {
        let count = self.saved.len();

        std::array::from_fn(|slot| {
            self.operands[slot]
                .filter(|&index| index < count)
                .or((slot < count).then_some(slot))
        })
    }

    pub fn set_operand(&mut self, slot: usize, index: usize, cx: &mut Context<Self>) {
        if index < self.saved.len()
            && let Some(operand) = self.operands.get_mut(slot)
        {
            *operand = Some(index);
            cx.notify();
        }
    }

    pub fn combine(&mut self, combine: Combine, name: &str, cx: &mut Context<Self>) -> bool {
        let chosen = self
            .operands()
            .map(|index| index.map(|index| &self.saved[index]));

        let (rows, named) = match (combine, chosen) {
            (Combine::Invert, [Some(a), _]) => (
                a.selection.complement(self.total()),
                text::inverted(&a.name),
            ),
            (Combine::Union, [Some(a), Some(b)]) => (
                a.selection.union(&b.selection),
                text::union(&a.name, &b.name),
            ),
            (Combine::Intersection, [Some(a), Some(b)]) => (
                a.selection.intersection(&b.selection),
                text::intersection(&a.name, &b.name),
            ),
            (Combine::Difference, [Some(a), Some(b)]) => (
                a.selection.difference(&b.selection),
                text::difference(&a.name, &b.name),
            ),
            _ => return false,
        };

        let name = match name.trim() {
            "" => named,
            name => name.to_string(),
        };
        self.keep(name, Arc::new(rows), cx);
        true
    }

    fn keep(&mut self, name: String, selection: Arc<Selection>, cx: &mut Context<Self>) {
        let shown = self.under_filter(&selection);

        match self.saved.iter_mut().find(|saved| saved.name == name) {
            Some(saved) => {
                saved.selection = selection;
                saved.shown = shown;
                saved.visible = true;
            }
            None => {
                let colour = self.free_colour();
                self.saved.push(Saved {
                    name,
                    selection,
                    shown,
                    colour,
                    visible: true,
                });
            }
        }

        self.relayer(cx);
    }

    fn free_colour(&self) -> usize {
        (0..SAVED_COLOURS)
            .find(|&colour| self.saved.iter().all(|saved| saved.colour != colour))
            .unwrap_or(self.saved.len() % SAVED_COLOURS)
    }

    pub(super) fn under_filter(&self, selection: &Arc<Selection>) -> Arc<Selection> {
        match self.filter.shown() {
            Some(passed) => Arc::new(selection.intersection(passed)),
            None => selection.clone(),
        }
    }

    pub(super) fn reshow_saved(&mut self) {
        let shown: Vec<Arc<Selection>> = self
            .saved
            .iter()
            .map(|saved| self.under_filter(&saved.selection))
            .collect();

        for (saved, shown) in self.saved.iter_mut().zip(shown) {
            saved.shown = shown;
        }
    }

    pub(super) fn relayer(&mut self, cx: &mut Context<Self>) {
        let mut layers: Vec<Layer> = self
            .saved
            .iter()
            .filter(|saved| saved.visible)
            .map(|saved| Layer {
                name: saved.name.clone(),
                ink: Ink::Saved(saved.colour),
                rows: saved.shown.clone(),
            })
            .collect();

        if !self.selection.is_empty() && !self.selection_is_scope() {
            layers.push(Layer {
                name: text::SELECTED_ROWS.into(),
                ink: Ink::Selection,
                rows: self.selection.clone(),
            });
        }

        self.layers = Arc::new(layers);
        self.generation += 1;

        self.summarise(cx);
        cx.notify();
    }
}
