use std::fs::File;
use std::io::{self, BufWriter};
use std::path::PathBuf;
use std::time::Instant;

use gpui::{AppContext, Context, Task};
use skytable_core::figure::{self, Figure};
use skytable_core::fits::{self, WriteError};
use skytable_core::table::visible;
use skytable_core::{ecsv, save};

use super::{Document, Loaded};
use crate::timing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Fits,
    Csv,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Fits => "fits",
            Format::Csv => "ecsv",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subset {
    All,
    Filtered,
    Selected,
}

pub enum Outcome {
    Wrote(PathBuf),
    Failed(PathBuf, WriteError),
}

#[derive(Default)]
pub struct Export {
    pub writing: usize,
    pub outcome: Option<Outcome>,
}

impl Document {
    pub fn rows_in(&self, subset: Subset) -> Option<usize> {
        match subset {
            Subset::All => Some(self.total()),
            Subset::Filtered => self.filter.shown().map(|passed| passed.count()),
            Subset::Selected => (!self.selection.is_empty()).then(|| self.selection.count()),
        }
    }

    pub fn export_table(
        &mut self,
        format: Format,
        subset: Subset,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        if self.data.table.columns().is_empty() {
            return;
        }
        let Some(listed) = self.listed(subset) else {
            return;
        };
        let data = self.data.clone();

        self.write(path, cx, move |out| {
            let table = &data.table;
            let rows: Vec<usize> = listed().into_iter().map(|row| row as usize).collect();

            match format {
                Format::Fits => fits::write(table, &rows, out),
                Format::Csv => Ok(ecsv::write(table, &rows, out)?),
            }
        });
    }

    pub fn copy(
        &self,
        subset: Subset,
        name: String,
        cx: &mut Context<Self>,
    ) -> Option<Task<Loaded>> {
        let listed = self.listed(subset)?;
        let data = self.data.clone();

        Some(cx.background_spawn(async move {
            let start = Instant::now();
            let rows = listed();
            let table = data.table.take(&rows);

            timing::report(format_args!(
                "copy {} of {} rows into a new table: {:.1} ms",
                rows.len(),
                data.table.rows(),
                timing::ms(start.elapsed()),
            ));
            Loaded::new(name, table, data.truncated)
        }))
    }

    fn listed(&self, subset: Subset) -> Option<impl FnOnce() -> Vec<u32> + Send + 'static> {
        let only = match subset {
            Subset::All => None,
            Subset::Filtered => Some(self.filter.shown()?.clone()),
            Subset::Selected if self.selection.is_empty() => return None,
            Subset::Selected => Some(self.selection.clone()),
        };
        let total = self.total();
        let order = self.order.clone();

        Some(move || visible(total, order.as_deref().map(Vec::as_slice), only.as_deref()))
    }

    pub fn export_plot(
        &mut self,
        draw: impl FnOnce() -> Figure + Send + 'static,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.write(path, cx, move |out| Ok(figure::write_png(&draw(), out)?));
    }

    pub fn export_animation(
        &mut self,
        draw: impl FnOnce(&mut BufWriter<&mut File>) -> io::Result<()> + Send + 'static,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.write(path, cx, move |out| Ok(draw(out)?));
    }

    fn write(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
        job: impl FnOnce(&mut BufWriter<&mut File>) -> Result<(), WriteError> + Send + 'static,
    ) {
        self.export.writing += 1;
        self.export.outcome = None;
        cx.notify();

        let target = path.clone();
        let task = cx.background_spawn(async move {
            let start = Instant::now();
            let written = save::replace(&target, job);

            timing::report(format_args!(
                "export {}: {:.1} ms",
                target.display(),
                timing::ms(start.elapsed()),
            ));
            written
        });

        cx.spawn(async move |this, cx| {
            let written = task.await;

            this.update(cx, |this, cx| {
                this.export.writing -= 1;
                this.export.outcome = Some(match written {
                    Ok(()) => Outcome::Wrote(path),
                    Err(error) => Outcome::Failed(path, error),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
