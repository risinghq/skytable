mod controls;
mod text;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, Styled, Task, Window, actions, div, px,
};
use rfd::AsyncFileDialog;
use skytable_core::fits;
use skytable_core::select::{Lasso, Selection};

use crate::dataset::{Dataset, PLOTS};
use crate::plot::{Fraction, OnStroke, Plot, Ramps, Raster, Stroke};
use crate::{theme, timing};

use controls::button;

actions!(skytable, [Open, ClearSelection, Quit]);

const TITLE: &str = "skytable";

enum Content {
    Empty,
    Loading(String),
    Failed(String),
    Ready(Rc<Dataset>),
}

pub struct Explorer {
    focus: FocusHandle,
    content: Content,
    selection: Rc<Selection>,
    generation: u64,
    ramps: Rc<Ramps>,
    rasters: [Rc<RefCell<Option<Raster>>>; 2],
    lassos: [Vec<Fraction>; 2],
    _loading: Option<Task<()>>,
}

impl Explorer {
    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let mut explorer = Self {
            focus,
            content: Content::Empty,
            selection: Rc::default(),
            generation: 0,
            ramps: Rc::new(Ramps {
                density: theme::density(),
                highlight: theme::highlight(),
            }),
            rasters: Default::default(),
            lassos: Default::default(),
            _loading: None,
        };

        if let Some(path) = path {
            explorer.load(path, window, cx);
        }

        explorer
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = AsyncFileDialog::new()
            .set_title("Abrir una tabla FITS")
            .add_filter("Tablas FITS", &["fits", "fit", "fts"])
            .add_filter("Todos los archivos", &["*"])
            .set_parent(window)
            .pick_file();

        cx.spawn_in(window, async move |this, cx| {
            let Some(file) = picked.await else {
                return;
            };

            this.update_in(cx, |this, window, cx| {
                this.load(file.path().to_path_buf(), window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into(),
        );

        self.content = Content::Loading(name.clone());
        self.clear();
        window.set_window_title(&format!("{name} — {TITLE}"));
        cx.notify();

        let read = cx.background_executor().spawn(async move {
            let start = Instant::now();
            let result = fits::read_path(&path).map(|table| Dataset::new(&path, table));

            (result, start.elapsed())
        });

        self._loading = Some(cx.spawn_in(window, async move |this, cx| {
            let (result, took) = read.await;

            this.update(cx, |this, cx| {
                this.content = match result {
                    Ok(dataset) => {
                        timing::report(format_args!(
                            "load {name}, {} rows: {:.1} ms",
                            dataset.table.rows(),
                            took.as_secs_f64() * 1e3,
                        ));
                        timing::start("first frame after load");

                        Content::Ready(Rc::new(dataset))
                    }
                    Err(error) => Content::Failed(text::read_error(&name, &error)),
                };
                this.generation += 1;
                cx.notify();
            })
            .ok();
        }));
    }

    fn clear(&mut self) {
        self.selection = Rc::default();
        self.lassos = Default::default();
        self.generation += 1;
    }

    fn stroke(&mut self, plot: usize, stroke: Stroke, cx: &mut Context<Self>) {
        let drawing = !self.lassos[plot].is_empty();

        match stroke {
            Stroke::Begin(at) => {
                self.lassos = Default::default();
                self.lassos[plot].push(at);
            }

            Stroke::Extend(_) | Stroke::End if !drawing => return,

            Stroke::Extend(at) => {
                let lasso = &mut self.lassos[plot];

                if lasso.last().is_some_and(|&last| last != at) {
                    lasso.push(at);
                }
            }

            Stroke::End => {
                let lasso = std::mem::take(&mut self.lassos[plot]);
                self.select(plot, &lasso);
            }
        }

        cx.notify();
    }

    fn select(&mut self, plot: usize, lasso: &[Fraction]) {
        let Content::Ready(dataset) = &self.content else {
            return;
        };
        let (Some((x, y)), Ok(axes)) = (dataset.columns(plot), &dataset.plots[plot]) else {
            return;
        };

        let vertices = lasso
            .iter()
            .map(|&(fx, fy)| (axes.x.scale.value(fx), axes.y.scale.value(fy)))
            .collect();

        let start = Instant::now();
        let selection = Lasso::new(vertices).map(|lasso| lasso.select(x, y));
        timing::report(format_args!(
            "lasso of {} vertices over {} rows: {:.1} ms",
            lasso.len(),
            x.len(),
            start.elapsed().as_secs_f64() * 1e3,
        ));
        timing::start("frame after lasso");

        self.selection = Rc::new(selection.unwrap_or_default());
        self.generation += 1;
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = match &self.content {
            Content::Ready(dataset) if self.selection.is_empty() => {
                Some((text::rows(dataset.table.rows()), false))
            }
            Content::Ready(dataset) => Some((
                text::selected(self.selection.count(), dataset.table.rows()),
                true,
            )),
            _ => None,
        };

        let name = match &self.content {
            Content::Ready(dataset) => Some(dataset.name.clone()),
            Content::Loading(name) => Some(name.clone()),
            _ => None,
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .px(px(16.0))
            .py(px(8.0))
            .bg(theme::neutral(1))
            .border_b_1()
            .border_color(theme::neutral(4))
            .child(button(
                "open",
                "Abrir archivo…",
                cx.listener(|this, _, window, cx| this.open(window, cx)),
            ))
            .children(name.map(|name| div().font_weight(FontWeight::SEMIBOLD).child(name)))
            .child(div().flex_1())
            .children(status.map(|(status, selected)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .when(!selected, |row| {
                        row.child(div().text_color(theme::neutral(11)).child(
                            "Dibuje un lazo en cualquiera de los gráficos para seleccionar filas",
                        ))
                    })
                    .child(
                        div()
                            .font_features(theme::tabular())
                            .when(selected, |label| label.font_weight(FontWeight::SEMIBOLD))
                            .child(status),
                    )
                    .when(selected, |row| {
                        row.child(button(
                            "clear",
                            "Limpiar selección",
                            cx.listener(|this, _, _, cx| {
                                this.clear();
                                cx.notify();
                            }),
                        ))
                    })
            }))
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let dataset = match &self.content {
            Content::Ready(dataset) => dataset.clone(),
            Content::Empty => {
                return notice("Abra un archivo FITS con una tabla binaria para empezar.");
            }
            Content::Loading(name) => return notice(format!("Cargando {name}…")),
            Content::Failed(message) => return notice(message.clone()),
        };

        let entity = cx.weak_entity();
        let on_stroke: OnStroke = Rc::new(move |plot, stroke, _, cx| {
            entity
                .update(cx, |this, cx| this.stroke(plot, stroke, cx))
                .ok();
        });

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(16.0))
            .p(px(16.0))
            .children(PLOTS.iter().enumerate().map(|(index, spec)| {
                let content: AnyElement = match &dataset.plots[index] {
                    Ok(_) => Plot {
                        index,
                        dataset: dataset.clone(),
                        selection: self.selection.clone(),
                        generation: self.generation,
                        ramps: self.ramps.clone(),
                        raster: self.rasters[index].clone(),
                        lasso: self.lassos[index].clone(),
                        on_stroke: on_stroke.clone(),
                    }
                    .element()
                    .into_any_element(),
                    Err(message) => div()
                        .p(px(16.0))
                        .text_color(theme::neutral(11))
                        .child(message.clone())
                        .into_any_element(),
                };

                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .p(px(16.0))
                    .bg(theme::neutral(1))
                    .border_1()
                    .border_color(theme::neutral(4))
                    .rounded(px(8.0))
                    .child(
                        div()
                            .text_size(theme::TEXT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(spec.title),
                    )
                    .child(div().flex_1().min_h_0().child(content))
            }))
            .into_any_element()
    }
}

impl Render for Explorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        timing::frame_started();
        if self.lassos.iter().any(|lasso| !lasso.is_empty()) {
            timing::lasso_frame();
        } else {
            timing::lasso_ended();
        }

        div()
            .key_context("Explorer")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, window, cx| this.open(window, cx)))
            .on_action(cx.listener(|this, _: &ClearSelection, _, cx| {
                this.clear();
                cx.notify();
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::neutral(2))
            .font_family(theme::FONT)
            .text_size(theme::TEXT_BODY)
            .text_color(theme::neutral(12))
            .child(self.toolbar(cx))
            .child(self.body(cx))
    }
}

fn notice(message: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .text_color(theme::neutral(11))
        .child(message.into())
        .into_any_element()
}
