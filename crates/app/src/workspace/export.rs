use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use rfd::AsyncFileDialog;

use super::panel::{error, hint, label, panel};
use super::{PANES, Workspace};
use crate::document::{Document, Format, Outcome, Pane, Subset};
use crate::plot::Sketch;
use crate::widgets::{button, disabled, icon_button, primary_button, radio};
use crate::{text, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub format: Format,
    pub subset: Subset,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            format: Format::Fits,
            subset: Subset::All,
        }
    }
}

impl Workspace {
    fn subset(&self, document: &Document) -> Subset {
        let chosen = self.export.subset;

        if document.rows_in(chosen).is_some() {
            chosen
        } else {
            Subset::All
        }
    }

    fn export_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let document = doc.read(cx);
        let format = self.export.format;
        let subset = self.subset(document);
        let extension = format.extension();
        let name = format!(
            "{}-{}.{extension}",
            stem(&document.data.name),
            suffix(subset)
        );
        let filter = match format {
            Format::Fits => text::FITS_TABLES,
            Format::Csv => text::CSV_TABLES,
        };

        let picked = AsyncFileDialog::new()
            .set_title(text::EXPORT_TABLE_TITLE)
            .set_file_name(name)
            .add_filter(filter, &[extension])
            .set_parent(window)
            .save_file();

        cx.spawn_in(window, async move |_, cx| {
            let Some(file) = picked.await else {
                return;
            };
            let path = with_extension(file.path(), extension);

            doc.update(cx, |document, cx| {
                document.export_table(format, subset, path, cx);
            });
        })
        .detach();
    }

    fn export_plot(&mut self, pane: Pane, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.document().cloned() else {
            return;
        };

        let document = doc.read(cx);
        let Some(sketch) = Sketch::new(document, pane) else {
            return;
        };
        let name = format!("{}-{}.png", stem(&document.data.name), pane_suffix(pane));

        let picked = AsyncFileDialog::new()
            .set_title(text::EXPORT_PLOT_TITLE)
            .set_file_name(name)
            .add_filter(text::PNG_IMAGES, &["png"])
            .set_parent(window)
            .save_file();

        cx.spawn_in(window, async move |_, cx| {
            let Some(file) = picked.await else {
                return;
            };
            let path = with_extension(file.path(), "png");

            doc.update(cx, |document, cx| {
                document.export_plot(move || sketch.draw(), path, cx);
            });
        })
        .detach();
    }
}

pub fn render(
    workspace: &Workspace,
    doc: &Entity<Document>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let document = doc.read(cx);

    let mut sections = Vec::new();
    sections.extend(status(document));
    sections.push(table_section(workspace, document, cx));
    sections.push(plots_section(document, cx));

    let close = icon_button("close-export", "×", text::CLOSE_EXPORT).on_click(cx.listener(
        |this, _, _, cx| {
            this.side = None;
            cx.notify();
        },
    ));

    panel("export", text::EXPORT, close, sections)
}

fn status(document: &Document) -> Option<AnyElement> {
    let export = &document.export;

    if export.writing > 0 {
        return Some(
            div()
                .id("export-status")
                .role(Role::Status)
                .text_color(theme::neutral(11))
                .child(text::WRITING)
                .into_any_element(),
        );
    }

    match export.outcome.as_ref()? {
        Outcome::Wrote(path) => Some(
            div()
                .id("export-status")
                .role(Role::Status)
                .child(text::wrote(path))
                .into_any_element(),
        ),
        Outcome::Failed(path, failure) => {
            let message = text::write_error(path, failure);

            error("export-error", Some(&message)).map(IntoElement::into_any_element)
        }
    }
}

fn table_section(
    workspace: &Workspace,
    document: &Document,
    cx: &Context<Workspace>,
) -> AnyElement {
    let format = workspace.export.format;
    let subset = workspace.subset(document);

    let format_option = |id: &'static str, label: &'static str, option: Format| {
        radio(id, label, format == option).on_click(cx.listener(move |this, _, _, cx| {
            this.export.format = option;
            cx.notify();
        }))
    };
    let formats = group(text::FORMAT)
        .child(format_option("format-fits", text::FITS, Format::Fits))
        .child(format_option("format-csv", text::CSV, Format::Csv))
        .child(hint(match format {
            Format::Fits => text::FITS_HINT,
            Format::Csv => text::CSV_HINT,
        }));

    let subset_option = |id: &'static str, option: Subset| {
        let rows = document.rows_in(option);
        let label = match option {
            Subset::All => text::subset_all(rows.unwrap_or_default()),
            Subset::Filtered => text::subset_filtered(rows),
            Subset::Selected => text::subset_selected(rows),
        };
        let choice = radio(id, label, subset == option);

        match (rows, option) {
            (Some(_), _) => choice.on_click(cx.listener(move |this, _, _, cx| {
                this.export.subset = option;
                cx.notify();
            })),
            (None, Subset::Filtered) => disabled(choice, text::NO_FILTER),
            (None, _) => disabled(choice, text::NO_ROWS_SELECTED),
        }
    };
    let subsets = group(text::ROWS)
        .child(subset_option("subset-all", Subset::All))
        .child(subset_option("subset-filtered", Subset::Filtered))
        .child(subset_option("subset-selected", Subset::Selected));

    let button = primary_button("export-table", text::EXPORT_TABLE_BUTTON);
    let empty = document.data.table.columns().is_empty();
    let export = if empty {
        disabled(button, text::NO_COLUMNS)
    } else {
        button.on_click(cx.listener(|this, _, window, cx| {
            this.export_table(window, cx);
        }))
    };

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(heading(
            "export-table-heading",
            text::EXPORT_TABLE,
            text::TABLE_HINT,
        ))
        .child(formats)
        .child(subsets)
        .child(div().flex().child(export))
        .when(empty, |section| section.child(hint(text::NO_COLUMNS)))
        .into_any_element()
}

fn plots_section(document: &Document, cx: &Context<Workspace>) -> AnyElement {
    let buttons = PANES.iter().filter_map(|&pane| {
        let (id, name) = match pane {
            Pane::Plot(index) => {
                document.plots.get(index)?;
                (("export-plot", index).into(), text::plot_name(index))
            }
            Pane::Histogram => {
                document.histogram.as_ref()?;
                ("export-histogram".into(), text::HISTOGRAM.to_string())
            }
        };

        let export: gpui::ElementId = id;
        Some(
            div().flex().child(
                button(export, text::export_plot(&name))
                    .debug_selector(move || format!("export-{}", pane_suffix(pane)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.export_plot(pane, window, cx);
                    })),
            ),
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(heading(
            "export-plots-heading",
            text::EXPORT_PLOTS,
            text::PLOTS_HINT,
        ))
        .children(buttons)
        .into_any_element()
}

fn group(name: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(name)
        .role(Role::RadioGroup)
        .aria_label(name)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(label(name))
}

fn heading(id: &'static str, title: &'static str, detail: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .id(id)
                .role(Role::Heading)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(hint(detail))
}

fn stem(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map_or_else(|| name.to_string(), |stem| stem.to_string_lossy().into())
}

fn suffix(subset: Subset) -> &'static str {
    match subset {
        Subset::All => "copia",
        Subset::Filtered => "filtradas",
        Subset::Selected => "seleccion",
    }
}

fn pane_suffix(pane: Pane) -> String {
    match pane {
        Pane::Plot(index) => format!("grafico-{}", index + 1),
        Pane::Histogram => "histograma".into(),
    }
}

fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let mut path = path.to_path_buf();

    if path.extension().is_none() {
        path.set_extension(extension);
    }

    path
}
