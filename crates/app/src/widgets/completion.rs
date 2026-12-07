use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, MouseButton, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, actions, anchored, deferred, div, px,
};
use skytable_expr::{Signature, functions, reference};

use super::input::{Changed, Submit, TextInput};
use crate::{text, theme};

actions!(completion, [Next, Previous, Accept, Dismiss]);

const CONTEXT: &str = "Completion";
const TYPING: &str = "Completion > TextInput";
const SHOWN: usize = 8;

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("down", Next, Some(TYPING)),
        KeyBinding::new("up", Previous, Some(TYPING)),
        KeyBinding::new("tab", Accept, Some(TYPING)),
        KeyBinding::new("escape", Dismiss, Some(TYPING)),
    ]
}

#[derive(Debug, PartialEq)]
pub struct Suggestions {
    pub range: Range<usize>,
    pub options: Vec<Suggestion>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Suggestion {
    Column(SharedString),
    Function(Signature),
}

impl Suggestion {
    fn label(&self) -> SharedString {
        match self {
            Suggestion::Column(name) => name.clone(),
            Suggestion::Function(signature) => signature.to_string().into(),
        }
    }

    fn written(&self, after: &str) -> String {
        match self {
            Suggestion::Column(name) => reference(name),
            Suggestion::Function(signature) if after.starts_with('(') => signature.name.into(),
            Suggestion::Function(signature) => format!("{}(", signature.name),
        }
    }
}

pub fn suggest(text: &str, cursor: usize, names: &[SharedString]) -> Option<Suggestions> {
    let before = &text[..cursor];
    let quoted = before.matches('"').count() % 2 == 1;
    let word = |c: char| c == '_' || c.is_alphanumeric();

    let (range, typed) = if quoted {
        let start = before.rfind('"')?;
        let end = cursor + usize::from(text[cursor..].starts_with('"'));

        (start..end, &before[start + 1..])
    } else {
        let start = before
            .char_indices()
            .rev()
            .take_while(|&(_, c)| word(c))
            .last()?
            .0;
        let after = text[cursor..].find(|c| !word(c));
        let end = after.map_or(text.len(), |after| cursor + after);

        (start..end, &before[start..])
    };

    if typed.is_empty() || (!quoted && typed.starts_with(|c: char| c.is_ascii_digit())) {
        return None;
    }

    let typed = typed.to_lowercase();
    let columns = names.iter().filter_map(|name| {
        let lower = name.to_lowercase();
        let at = lower.find(&typed)?;

        (lower != typed).then(|| (at > 0, Suggestion::Column(name.clone())))
    });
    let calls = functions()
        .iter()
        .filter(|signature| !quoted && signature.name.starts_with(&typed))
        .map(|&signature| (false, Suggestion::Function(signature)));

    let mut found: Vec<(bool, Suggestion)> = columns.chain(calls).collect();
    found.sort_by_key(|(inside, _)| *inside);

    let options: Vec<Suggestion> = found
        .into_iter()
        .take(SHOWN)
        .map(|(_, option)| option)
        .collect();

    (!options.is_empty()).then_some(Suggestions { range, options })
}

pub struct ExpressionField {
    id: SharedString,
    input: Entity<TextInput>,
    names: Vec<SharedString>,
    open: bool,
    highlighted: Option<usize>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<Submit> for ExpressionField {}

impl ExpressionField {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(label, cx).labelled());

        let changed = cx.subscribe(&input, |this: &mut Self, _, _: &Changed, cx| {
            this.open = true;
            this.highlighted = None;
            cx.notify();
        });
        let submitted = cx.subscribe_in(&input, window, |this, _, _: &Submit, window, cx| {
            this.submit(window, cx);
        });
        let observed = cx.observe(&input, |_, _, cx| cx.notify());

        Self {
            id: id.into(),
            input,
            names: Vec::new(),
            open: false,
            highlighted: None,
            _subscriptions: [changed, submitted, observed],
        }
    }

    pub fn text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.open = false;
        self.input.update(cx, |input, cx| input.set_text(text, cx));
    }

    pub fn set_names(&mut self, names: Vec<SharedString>, cx: &mut Context<Self>) {
        if self.names != names {
            self.names = names;
            cx.notify();
        }
    }

    pub fn set_error(
        &mut self,
        error: Option<(SharedString, Option<Range<usize>>)>,
        cx: &mut Context<Self>,
    ) {
        let (error, span) = error.unzip();

        self.input
            .update(cx, |input, cx| input.set_error(error, span.flatten(), cx));
    }

    fn suggestions(&self, window: &Window, cx: &App) -> Option<Suggestions> {
        let input = self.input.read(cx);

        if !self.open || !input.focus_handle(cx).is_focused(window) {
            return None;
        }

        suggest(input.text(), input.cursor(), &self.names)
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.suggestions(window, cx) else {
            cx.propagate();
            return;
        };

        let count = shown.options.len() as isize;
        let next = match self.highlighted {
            Some(current) => (current as isize + by).rem_euclid(count),
            None if by > 0 => 0,
            None => count - 1,
        };
        self.highlighted = Some(next as usize);
        cx.notify();
    }

    fn accept(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.suggestions(window, cx) else {
            return;
        };
        let Some(option) = shown.options.get(index) else {
            return;
        };

        let written = option.written(&self.input.read(cx).text()[shown.range.end..]);
        self.input.update(cx, |input, cx| {
            input.complete(shown.range, &written, window, cx);
        });

        self.open = false;
        self.highlighted = None;
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlighted
            && self.suggestions(window, cx).is_some()
        {
            self.accept(index, window, cx);
            return;
        }

        self.open = false;
        cx.emit(Submit);
        cx.notify();
    }

    fn on_accept(&mut self, _: &Accept, window: &mut Window, cx: &mut Context<Self>) {
        if self.suggestions(window, cx).is_none() {
            cx.propagate();
            return;
        }

        self.accept(self.highlighted.unwrap_or(0), window, cx);
    }

    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.suggestions(window, cx).is_none() {
            cx.propagate();
            return;
        }

        self.open = false;
        self.highlighted = None;
        cx.notify();
    }

    fn list(&self, shown: Suggestions, cx: &Context<Self>) -> impl IntoElement + use<> {
        let count = shown.options.len();
        let highlighted = self.highlighted;

        let options = shown
            .options
            .into_iter()
            .enumerate()
            .map(|(index, option)| {
                let current = highlighted == Some(index);
                let name = option.label();

                div()
                    .id(("suggestion", index))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .aria_selected(current)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .items_center()
                    .h(theme::ROW)
                    .px(px(8.0))
                    .rounded(px(4.0))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .cursor_pointer()
                    .map(|option| {
                        if current {
                            option.bg(theme::accent_soft())
                        } else {
                            option.hover(|style| style.bg(theme::neutral(3)))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| this.accept(index, window, cx)),
                    )
                    .child(name)
            });

        deferred(
            anchored().snap_to_window_with_margin(px(8.0)).child(
                div()
                    .id("suggestions")
                    .role(Role::ListBox)
                    .aria_label(text::SUGGESTIONS)
                    .occlude()
                    .mt(theme::CONTROL + px(4.0))
                    .min_w(px(200.0))
                    .max_w(px(320.0))
                    .p(px(4.0))
                    .bg(theme::neutral(1))
                    .border_1()
                    .border_color(theme::neutral(6))
                    .rounded(theme::RADIUS)
                    .shadow_md()
                    .children(options),
            ),
        )
        .with_priority(2)
    }
}

impl Render for ExpressionField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.suggestions(window, cx);

        div()
            .id(self.id.clone())
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Next, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &Previous, window, cx| this.step(-1, window, cx)))
            .on_action(cx.listener(Self::on_accept))
            .on_action(cx.listener(Self::on_dismiss))
            .child(self.input.clone())
            .when_some(shown, |field, shown| field.child(self.list(shown, cx)))
    }
}

impl Focusable for ExpressionField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_the_columns_that_match_the_word_at_the_cursor() {
        let names: Vec<SharedString> = [
            "parallax",
            "parallax_error",
            "ra_parallax_corr",
            "flux (e-/s)",
            "Phot_G",
        ]
        .map(SharedString::from)
        .to_vec();

        let cases = [
            (
                "prefix matches come first",
                "5 * paral|",
                Some((4..9, vec!["parallax", "parallax_error", "ra_parallax_corr"])),
            ),
            (
                "the whole word is replaced",
                "parallax_e|rr > 0",
                Some((0..12, vec!["parallax_error"])),
            ),
            ("case is ignored", "phot|", Some((0..4, vec!["Phot_G"]))),
            (
                "an open quote takes any character",
                "\"flux (|",
                Some((0..7, vec!["flux (e-/s)"])),
            ),
            (
                "the closing quote is replaced",
                "\"flu|\" > 0",
                Some((0..5, vec!["flux (e-/s)"])),
            ),
            ("a number is not a name", "1e5|", None),
            ("no word before the cursor", "parallax |", None),
            ("nothing matches", "zeta|", None),
            (
                "functions follow the columns that start the same",
                "p|",
                Some((
                    0..1,
                    vec![
                        "parallax",
                        "parallax_error",
                        "Phot_G",
                        "pow(x, y)",
                        "pm_l(ra, dec, pmra, pmdec)",
                        "pm_b(ra, dec, pmra, pmdec)",
                        "ra_parallax_corr",
                    ],
                )),
            ),
            (
                "a function's whole name offers its call",
                "1 + sep|",
                Some((4..7, vec!["sep(ra, dec, ra0, dec0)"])),
            ),
            (
                "functions match only from the start",
                "ra|",
                Some((0..2, vec!["ra_parallax_corr", "parallax", "parallax_error"])),
            ),
            ("a quoted name offers no function", "\"ga|", None),
        ];

        for (name, marked, want) in cases {
            let cursor = marked.find('|').expect("a cursor mark");
            let text = marked.replace('|', "");
            let got = suggest(&text, cursor, &names).map(|shown| {
                let labels: Vec<SharedString> =
                    shown.options.iter().map(Suggestion::label).collect();
                (shown.range, labels)
            });

            let want = want.map(|(range, labels)| {
                (range, labels.into_iter().map(SharedString::from).collect())
            });
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn accepting_writes_a_column_reference_or_a_call() {
        let sep = skytable_expr::function("sep").expect("the sep function");
        let cases = [
            (
                "a plain column",
                Suggestion::Column("parallax".into()),
                "",
                "parallax",
            ),
            (
                "a column that needs quotes",
                Suggestion::Column("flux (e-/s)".into()),
                "",
                "\"flux (e-/s)\"",
            ),
            (
                "a function opens its call",
                Suggestion::Function(sep),
                " > 1",
                "sep(",
            ),
            (
                "a function before a parenthesis",
                Suggestion::Function(sep),
                "(ra, dec, 0, 0)",
                "sep",
            ),
        ];

        for (name, option, after, want) in cases {
            assert_eq!(option.written(after), want, "{name}");
        }
    }
}
