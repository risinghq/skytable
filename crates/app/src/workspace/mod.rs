mod archive;
mod crossmatch;
mod export;
mod expressions;
mod menu;
mod panel;
mod selections;
mod settings;
mod sidebar;
mod toolbar;

pub use menu::bindings;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

pub use archive::Services;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, DragMoveEvent, EmptyView, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render, Role,
    SharedString, Size, StatefulInteractiveElement, Styled, Subscription, Window, actions,
    anchored, deferred, div, point, px, size,
};
use rfd::AsyncFileDialog;

use crate::document::{self, Document, Pane, Retired};
use crate::plot::{self, Pointer, Ranges};
use crate::table::{self, Grid};
use crate::widgets::{Submit, TextInput, button, icon_button, primary_button, tooltip};
use crate::{text, theme, timing};

actions!(skytable, [Open, Escape, Quit, FocusNext, FocusPrevious]);

const TITLE: &str = "skytable";
const GAP: Pixels = px(8.0);
const SETTINGS_WIDTH: f32 = 320.0;

const SIDEBAR_WIDTHS: (f32, f32) = (180.0, 400.0);
const COLUMNS_WIDTHS: (f32, f32) = (240.0, 900.0);
const SHORTEST_PLOTS: f32 = 160.0;
const SHORTEST_TABLE: f32 = 200.0;
const NARROWEST_GRID: f32 = 320.0;
const BANNER: f32 = 40.0;
const BANNERS: f32 = 2.0;

const PANES: [Pane; 3] = [Pane::Plot(0), Pane::Plot(1), Pane::Histogram];

pub fn smallest_window() -> Size<Pixels> {
    let panes = SIDEBAR_WIDTHS.0 + NARROWEST_GRID + COLUMNS_WIDTHS.0 + SETTINGS_WIDTH;
    let width = (px(panes) + GAP * 5.0).max(px(toolbar::NARROWEST));
    let height = toolbar::HEIGHT + BANNER * BANNERS + SHORTEST_PLOTS + SHORTEST_TABLE;

    size(width, px(height) + GAP * (3.0 + BANNERS))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Expressions,
    Settings,
    Export,
    Archive,
    Crossmatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Divider {
    Sidebar,
    Plots,
    Columns,
}

struct Sizes {
    sidebar: f32,
    plots: f32,
    columns: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            sidebar: 240.0,
            plots: 380.0,
            columns: 624.0,
        }
    }
}

struct Opened {
    doc: Entity<Document>,
    _observer: Subscription,
}

struct Loading {
    id: u64,
    name: String,
}

pub struct Workspace {
    focus: FocusHandle,
    tables: Vec<Opened>,
    active: usize,
    loading: Vec<Loading>,
    loads: u64,
    error: Option<String>,
    sizes: Sizes,
    side: Option<Side>,
    expressions: expressions::Expressions,
    export: export::Choices,
    archive: archive::Archive,
    crossmatch: crossmatch::Crossmatch,
    menu: Option<menu::Menu>,
    fields: [FocusHandle; menu::FIELDS],
    name: Entity<TextInput>,
    retired: Retired,
    pointers: [Rc<Pointer>; PANES.len()],
    ranges: Ranges,
    grid: Grid,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(
        paths: Vec<PathBuf>,
        services: Services,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let name = cx.new(|cx| TextInput::new(text::SELECTION_NAME, cx));
        let submitted = cx.subscribe(&name, |this: &mut Self, _, _: &Submit, cx| this.save(cx));
        let (expressions, mut subscriptions) = expressions::Expressions::new(window, cx);
        let (crossmatch, crossmatched) = crossmatch::Crossmatch::new(
            services.xmatch.clone(),
            services.mirrors.clone(),
            window,
            cx,
        );
        let (archive, queried) = archive::Archive::new(services, window, cx);
        subscriptions.extend(queried);
        subscriptions.extend(crossmatched);
        subscriptions.push(submitted);

        let ranges = Ranges::new(&PANES, cx);
        subscriptions.extend(ranges.inputs().into_iter().map(|(slot, input)| {
            cx.subscribe(&input, move |this: &mut Self, _, _: &Submit, cx| {
                this.apply_range(slot, cx);
            })
        }));

        let mut workspace = Self {
            focus,
            tables: Vec::new(),
            active: 0,
            loading: Vec::new(),
            loads: 0,
            error: None,
            sizes: Sizes::default(),
            side: None,
            expressions,
            export: export::Choices::default(),
            archive,
            crossmatch,
            menu: None,
            fields: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            name,
            retired: Retired::default(),
            pointers: Default::default(),
            ranges,
            grid: Grid::new(cx),
            _subscriptions: subscriptions,
        };

        for path in paths {
            workspace.load(path, window, cx);
        }

        workspace
    }

    fn document(&self) -> Option<&Entity<Document>> {
        self.tables.get(self.active).map(|open| &open.doc)
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = AsyncFileDialog::new()
            .set_title(text::OPEN_TITLE)
            .add_filter(
                text::TABLE_FILTER,
                &[
                    "fits", "fit", "fts", "vot", "votable", "xml", "csv", "ecsv", "tsv",
                ],
            )
            .add_filter(text::ALL_FILTER, &["*"])
            .set_parent(window)
            .pick_file();

        cx.spawn_in(window, async move |this, cx| {
            let Some(file) = picked.await else {
                return;
            };

            this.update_in(cx, |this, window, cx| {
                this.load(file.path().to_path_buf(), window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into(),
        );

        self.loads += 1;
        let id = self.loads;
        self.loading.push(Loading {
            id,
            name: name.clone(),
        });
        self.error = None;
        cx.notify();

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let loaded = document::load(&path, false);

            (loaded, start.elapsed())
        });

        cx.spawn_in(window, async move |this, cx| {
            let (loaded, took) = job.await;

            this.update_in(cx, |this, window, cx| {
                this.loading.retain(|loading| loading.id != id);

                match loaded {
                    Ok(loaded) => {
                        timing::report(format_args!(
                            "load {name}, {} rows: {:.1} ms",
                            loaded.dataset.table.rows(),
                            timing::ms(took),
                        ));
                        timing::start("first frame after load");

                        let retired = this.retired.clone();
                        let doc = cx.new(|_| Document::new(loaded, retired));
                        this.add(doc, window, cx);
                    }
                    Err(error) => this.error = Some(text::read_error(&name, &error)),
                }

                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add(&mut self, doc: Entity<Document>, window: &mut Window, cx: &mut Context<Self>) {
        let observer = cx.observe(&doc, |this, _, cx| {
            this.sync_names(cx);
            this.sync_ranges(cx);
            cx.notify();
        });

        self.tables.push(Opened {
            doc,
            _observer: observer,
        });
        self.activate(self.tables.len() - 1, window, cx);
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = index;
        self.menu = None;
        self.name.update(cx, |name, cx| name.clear(cx));
        self.reset_expressions(cx);
        self.ranges.forget();
        self.sync_ranges(cx);

        let title = match self.document() {
            Some(doc) => format!("{} — {TITLE}", doc.read(cx).data.name),
            None => TITLE.into(),
        };
        window.set_window_title(&title);
        cx.notify();
    }

    fn close(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tables.len() {
            return;
        }

        let closed = self.tables.remove(index);
        closed.doc.update(cx, |document, _| document.release());

        let active = if self.active > index {
            self.active - 1
        } else {
            self.active.min(self.tables.len().saturating_sub(1))
        };
        self.activate(active, window, cx);
    }

    fn sync_ranges(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.document().cloned() {
            self.ranges.sync(&doc, cx);
        }
    }

    fn apply_range(&mut self, slot: usize, cx: &mut Context<Self>) {
        if let Some(doc) = self.document().cloned() {
            self.ranges.apply(slot, &doc, cx);
            cx.notify();
        }
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            self.close_menu(window, cx);
            return;
        }

        if let Some(doc) = self.document() {
            doc.update(cx, |document, cx| document.clear_selection(cx));
        }
    }

    fn toggle_side(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.side = (self.side != Some(side)).then_some(side);
        self.menu = None;

        match self.side {
            Some(Side::Expressions) => self.focus_filter(window, cx),
            Some(Side::Archive) => self.focus_query(window, cx),
            Some(Side::Crossmatch) => self.focus_crossmatch(window, cx),
            _ => {}
        }

        cx.notify();
    }

    fn side_panel(&self, doc: Option<&Entity<Document>>, cx: &Context<Self>) -> Option<AnyElement> {
        let panel = match (self.side?, doc) {
            (Side::Archive, _) => archive::render(self, cx).into_any_element(),
            (Side::Crossmatch, _) => crossmatch::render(self, cx).into_any_element(),
            (Side::Expressions, Some(doc)) => expressions::render(self, doc, cx).into_any_element(),
            (Side::Settings, Some(doc)) => settings::render(self, doc, cx).into_any_element(),
            (Side::Export, Some(doc)) => export::render(self, doc, cx).into_any_element(),
            (_, None) => return None,
        };

        Some(panel)
    }

    fn resize(&mut self, event: &DragMoveEvent<Divider>, cx: &mut Context<Self>) {
        let bounds = event.bounds;
        let at = event.event.position;
        let side = if self.side.is_some() {
            SETTINGS_WIDTH
        } else {
            0.0
        } + f32::from(GAP);

        match *event.drag(cx) {
            Divider::Sidebar => {
                let (least, most) = SIDEBAR_WIDTHS;
                self.sizes.sidebar = f32::from(at.x - bounds.left() - GAP).clamp(least, most);
            }
            Divider::Plots => {
                let most = f32::from(bounds.size.height) - SHORTEST_TABLE;
                self.sizes.plots = f32::from(at.y - bounds.top() - GAP)
                    .clamp(SHORTEST_PLOTS, most.max(SHORTEST_PLOTS));
            }
            Divider::Columns => {
                let (least, most) = COLUMNS_WIDTHS;
                let width = f32::from(bounds.right() - at.x - GAP) - side;
                self.sizes.columns = width.clamp(least, most);
            }
        }

        cx.notify();
    }

    fn main(&self, doc: &Entity<Document>, cx: &Context<Self>) -> AnyElement {
        let plots = div()
            .flex()
            .flex_shrink(1.0)
            .min_h(px(SHORTEST_PLOTS))
            .gap(GAP)
            .h(px(self.sizes.plots))
            .children(PANES.iter().zip(&self.pointers).map(|(&pane, pointer)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(plot::pane(doc, pane, pointer, cx))
            }));

        let lower = div()
            .flex()
            .flex_1()
            .min_h(px(SHORTEST_TABLE))
            .child(
                div()
                    .debug_selector(|| "grid".into())
                    .flex_1()
                    .min_w(px(NARROWEST_GRID))
                    .h_full()
                    .child(self.grid.render(doc, cx)),
            )
            .child(divider(Divider::Columns))
            .child(
                div()
                    .debug_selector(|| "columns-pane".into())
                    .flex_shrink(1.0)
                    .min_w(px(COLUMNS_WIDTHS.0))
                    .w(px(self.sizes.columns))
                    .h_full()
                    .child(table::columns(doc, cx)),
            );

        div()
            .id("main")
            .role(Role::Main)
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(NARROWEST_GRID + COLUMNS_WIDTHS.0) + GAP)
            .child(plots)
            .child(divider(Divider::Plots))
            .child(lower)
            .into_any_element()
    }

    fn empty(&self, cx: &Context<Self>) -> AnyElement {
        let message = match self.loading.last() {
            Some(loading) => text::loading(&loading.name),
            None => text::START.into(),
        };

        div()
            .id("main")
            .role(Role::Main)
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(16.0))
            .child(div().text_color(theme::neutral(11)).child(message))
            .when(self.loading.is_empty(), |main| {
                main.child(
                    div()
                        .flex()
                        .gap(px(12.0))
                        .child(
                            primary_button("open-empty", text::OPEN)
                                .on_click(cx.listener(|this, _, window, cx| this.open(window, cx))),
                        )
                        .child(
                            button("archive-empty", text::QUERY_ARCHIVE)
                                .debug_selector(|| "archive-empty".into())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_side(Side::Archive, window, cx);
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    fn notices(&self, cx: &Context<Self>) -> impl IntoElement {
        let truncated = self
            .document()
            .is_some_and(|doc| doc.read(cx).data.truncated);

        div()
            .flex()
            .flex_col()
            .flex_none()
            .when(truncated, |notices| {
                notices.child(
                    banner("truncated", Role::Banner)
                        .child(
                            div()
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text::TRUNCATED_TITLE),
                        )
                        .child(message("truncated-message", text::TRUNCATED)),
                )
            })
            .children(self.error.clone().map(|error| {
                banner("error", Role::Alert)
                    .child(message("error-message", error))
                    .child(
                        icon_button("dismiss", "×", text::DISMISS).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.error = None;
                                cx.notify();
                            },
                        )),
                    )
            }))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        timing::frame_started();
        for image in self.retired.borrow_mut().drain(..) {
            window.drop_image(image).ok();
        }

        let doc = self.document().cloned();
        let main = match &doc {
            Some(doc) => self.main(doc, cx),
            None => self.empty(cx),
        };

        let body = div()
            .flex()
            .flex_1()
            .min_h_0()
            .p(GAP)
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<Divider>, _, cx| {
                this.resize(event, cx);
            }))
            .child(sidebar::render(self, doc.as_ref(), cx))
            .child(divider(Divider::Sidebar))
            .child(main)
            .when_some(self.side_panel(doc.as_ref(), cx), |body, panel| {
                body.child(div().w(GAP).flex_none()).child(panel)
            });

        div()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, window, cx| this.open(window, cx)))
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.escape(window, cx)))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::neutral(2))
            .font_family(theme::FONT)
            .text_size(theme::TEXT_BODY)
            .text_color(theme::neutral(12))
            .child(toolbar::render(self, doc.as_ref(), cx))
            .child(self.notices(cx))
            .child(body)
            .when(self.menu.is_some(), |root| root.child(backdrop(window, cx)))
    }
}

fn backdrop(window: &Window, cx: &Context<Workspace>) -> impl IntoElement {
    let size = window.viewport_size();

    deferred(
        anchored().position(point(px(0.0), px(0.0))).child(
            div()
                .id("menu-backdrop")
                .occlude()
                .w(size.width)
                .h(size.height)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_menu(window, cx)),
                ),
        ),
    )
    .with_priority(1)
}

fn banner(id: &'static str, role: Role) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(role)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .mx(GAP)
        .mt(GAP)
        .h(px(BANNER))
        .px(px(16.0))
        .rounded(px(8.0))
        .bg(theme::warning_soft())
        .border_1()
        .border_color(theme::warning_line())
        .text_color(theme::warning_ink())
}

fn message(id: &'static str, content: impl Into<SharedString>) -> impl IntoElement {
    let content = content.into();

    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .tooltip(tooltip(content.clone()))
        .child(content)
}

fn divider(which: Divider) -> impl IntoElement {
    let across = which != Divider::Plots;
    let id: SharedString = format!("{which:?}-divider").to_lowercase().into();

    div()
        .id(id)
        .role(Role::Splitter)
        .aria_label(text::RESIZE)
        .tooltip(tooltip(text::RESIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .group("divider")
        .map(|handle| {
            if across {
                handle.w(GAP).h_full().cursor_col_resize()
            } else {
                handle.h(GAP).w_full().cursor_row_resize()
            }
        })
        .child(
            div()
                .bg(theme::neutral(6))
                .rounded(px(2.0))
                .group_hover("divider", |line| line.bg(theme::accent()))
                .map(|line| {
                    if across {
                        line.w(px(2.0)).h(px(32.0))
                    } else {
                        line.h(px(2.0)).w(px(32.0))
                    }
                }),
        )
        .on_drag(which, |_, _, _, cx| cx.new(|_| EmptyView))
}
