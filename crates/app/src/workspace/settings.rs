use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Role, ScrollHandle, StatefulInteractiveElement, Styled,
    Window, actions, anchored, deferred, div, px,
};

use super::{SETTINGS_WIDTH, Workspace};
use skytable_core::table::Table;

use crate::document::{Document, Which};
use crate::widgets::{button, checkbox, icon_button};
use crate::{text, theme};

actions!(axis_menu, [Previous, Next, First, Last]);

const CONTEXT: &str = "AxisMenu";
const MENU_HEIGHT: f32 = 320.0;

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("up", Previous, Some(CONTEXT)),
        KeyBinding::new("down", Next, Some(CONTEXT)),
        KeyBinding::new("home", First, Some(CONTEXT)),
        KeyBinding::new("end", Last, Some(CONTEXT)),
    ]
}

pub struct Menu {
    plot: usize,
    which: Which,
    options: Vec<FocusHandle>,
    scroll: ScrollHandle,
}

impl Menu {
    fn is_for(&self, plot: usize, which: Which) -> bool {
        (self.plot, self.which) == (plot, which)
    }
}

fn field(plot: usize, which: Which) -> usize {
    plot * 2 + which as usize
}

impl Workspace {
    fn toggle_menu(
        &mut self,
        plot: usize,
        which: Which,
        current: usize,
        columns: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.is_for(plot, which))
        {
            self.close_menu(window, cx);
            return;
        }

        let options: Vec<FocusHandle> = (0..columns)
            .map(|_| cx.focus_handle().tab_stop(true))
            .collect();
        let scroll = ScrollHandle::new();

        options[current].focus(window, cx);
        scroll.scroll_to_item(current);
        self.menu = Some(Menu {
            plot,
            which,
            options,
            scroll,
        });
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else {
            return;
        };

        self.fields[field(menu.plot, menu.which)].focus(window, cx);
        cx.notify();
    }

    fn move_in_menu(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.menu else {
            return;
        };

        let last = menu.options.len() as isize - 1;
        let target = match menu
            .options
            .iter()
            .position(|option| option.is_focused(window))
        {
            Some(at) => (at as isize).saturating_add(step).clamp(0, last),
            None => 0,
        } as usize;

        menu.options[target].focus(window, cx);
        menu.scroll.scroll_to_item(target);
        cx.notify();
    }
}

pub fn render(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let count = doc.read(cx).plots.len();
    let sections: Vec<AnyElement> = (0..count)
        .map(|plot| section(workspace, doc, plot, cx))
        .collect();

    div()
        .id("settings")
        .debug_selector(|| "settings-panel".into())
        .role(Role::Complementary)
        .aria_label(text::PLOT_SETTINGS)
        .flex()
        .flex_col()
        .flex_none()
        .w(px(SETTINGS_WIDTH))
        .bg(theme::neutral(1))
        .border_1()
        .border_color(theme::neutral(4))
        .rounded(px(8.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(40.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .border_b_1()
                .border_color(theme::neutral(4))
                .child(
                    div()
                        .id("settings-title")
                        .role(Role::Heading)
                        .flex_1()
                        .text_size(theme::TEXT_TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::PLOT_SETTINGS),
                )
                .child(
                    icon_button("close-settings", "×", text::CLOSE_SETTINGS).on_click(cx.listener(
                        |this, _, window, cx| {
                            this.settings = false;
                            this.close_menu(window, cx);
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(
            div()
                .id("settings-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(24.0))
                .p(px(16.0))
                .overflow_y_scroll()
                .children(sections),
        )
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
        let column = data.table.columns()[setting.column].name.clone();
        let menu = workspace
            .menu
            .as_ref()
            .filter(|menu| menu.is_for(plot, which));
        let open = menu.is_some();
        let key = field(plot, which);
        let current = setting.column;
        let columns = data.table.columns().len();

        let choose = div()
            .id(("axis-column", key))
            .role(Role::ComboBox)
            .aria_label(text::column_choice(label, &column))
            .aria_expanded(open)
            .track_focus(&workspace.fields[key])
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(theme::CONTROL)
            .px(px(8.0))
            .rounded(theme::RADIUS)
            .border_1()
            .border_color(if open {
                theme::accent()
            } else {
                theme::neutral(6)
            })
            .focus_visible(|style| style.border_color(theme::accent()))
            .bg(theme::neutral(1))
            .hover(|style| style.bg(theme::neutral(3)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_menu(plot, which, current, columns, window, cx);
            }))
            .child(div().flex_1().min_w_0().overflow_hidden().child(column))
            .child(
                div()
                    .text_color(theme::neutral(11))
                    .child(if open { "↑" } else { "↓" }),
            );

        let inverted = setting.inverted;
        let invert = {
            let doc = doc.clone();

            checkbox(("invert", key), text::invert(label), inverted).on_click(
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    doc.update(cx, |document, cx| document.invert(plot, which, cx));
                },
            )
        };

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(theme::TEXT_SMALL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::neutral(11))
                    .child(label),
            )
            .child(
                div()
                    .relative()
                    .child(choose)
                    .when_some(menu, |field, menu| {
                        field.child(options(doc, &data.table, menu, current, cx))
                    }),
            )
            .child(invert)
    };

    let restore = {
        let doc = doc.clone();

        button(("restore-axes", plot), text::RESTORE_AXES).on_click(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                doc.update(cx, |document, cx| document.restore_axes(plot, cx));
            },
        )
    };

    let x = axis(Which::X);
    let y = axis(Which::Y);

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .id(("settings-plot", plot))
                .role(Role::Heading)
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::plot_name(plot)),
                )
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::neutral(11))
                        .child(title),
                ),
        )
        .child(x)
        .child(y)
        .child(div().flex().child(restore))
        .into_any_element()
}

fn options(
    doc: &Entity<Document>,
    table: &Table,
    menu: &Menu,
    current: usize,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let (plot, which) = (menu.plot, menu.which);

    let options = table.columns().iter().enumerate().map(|(index, column)| {
        let chosen = index == current;
        let doc = doc.clone();

        div()
            .id(("axis-option", index))
            .debug_selector(|| format!("axis-option-{}", column.name))
            .role(Role::ListBoxOption)
            .aria_label(column.name.clone())
            .aria_selected(chosen)
            .track_focus(&menu.options[index])
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_h(theme::ROW)
            .px(px(8.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|style| style.border_color(theme::accent()))
            .cursor_pointer()
            .when(chosen, |option| {
                option
                    .bg(theme::accent_soft())
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .hover(|style| style.bg(theme::neutral(3)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close_menu(window, cx);
                doc.update(cx, |document, cx| {
                    document.set_column(plot, which, index, cx)
                });
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(column.name.clone()),
            )
            .children(column.unit.clone().map(|unit| {
                div()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::neutral(11))
                    .child(unit)
            }))
    });

    deferred(
        anchored().snap_to_window_with_margin(px(8.0)).child(
            div()
                .id("axis-menu")
                .role(Role::ListBox)
                .key_context(CONTEXT)
                .on_action(cx.listener(|this, _: &Previous, window, cx| {
                    this.move_in_menu(-1, window, cx);
                }))
                .on_action(cx.listener(|this, _: &Next, window, cx| {
                    this.move_in_menu(1, window, cx);
                }))
                .on_action(cx.listener(|this, _: &First, window, cx| {
                    this.move_in_menu(isize::MIN, window, cx);
                }))
                .on_action(cx.listener(|this, _: &Last, window, cx| {
                    this.move_in_menu(isize::MAX, window, cx);
                }))
                .track_scroll(&menu.scroll)
                .occlude()
                .mt(theme::CONTROL + px(4.0))
                .w(px(SETTINGS_WIDTH - 32.0))
                .max_h(px(MENU_HEIGHT))
                .overflow_y_scroll()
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
