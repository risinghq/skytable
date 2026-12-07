use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context};

use super::scope::{self, Calculated, Problem};
use super::{Dataset, Document};
use crate::timing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Add,
    Edit(usize),
    Delete(usize),
}

impl Document {
    pub fn add_column(
        &mut self,
        definition: Calculated,
        cx: &mut Context<Self>,
    ) -> Result<(), Problem> {
        let mut next = self.calculated.clone();
        next.push(definition);

        self.change_columns(next, Change::Add, cx)
    }

    pub fn edit_column(
        &mut self,
        index: usize,
        definition: Calculated,
        cx: &mut Context<Self>,
    ) -> Result<(), Problem> {
        let mut next = self.calculated.clone();
        let Some(slot) = next.get_mut(index) else {
            return Ok(());
        };
        if *slot == definition {
            return Ok(());
        }
        *slot = definition;

        self.change_columns(next, Change::Edit(index), cx)
    }

    pub fn delete_column(&mut self, index: usize, cx: &mut Context<Self>) -> Result<(), Problem> {
        if index >= self.calculated.len() {
            return Ok(());
        }

        let mut next = self.calculated.clone();
        next.remove(index);

        self.change_columns(next, Change::Delete(index), cx)
    }

    fn change_columns(
        &mut self,
        next: Vec<Calculated>,
        change: Change,
        cx: &mut Context<Self>,
    ) -> Result<(), Problem> {
        if self.deriving {
            return Err(Problem::Busy);
        }

        let (edited, from) = match change {
            Change::Add => (Some(next.len() - 1), self.calculated.len()),
            Change::Edit(index) => (Some(index), index),
            Change::Delete(index) => (None, index),
        };
        scope::check(
            &self.data.table,
            self.data.base,
            &next,
            edited,
            &self.filter.text,
        )?;

        let previous = std::mem::replace(&mut self.calculated, next.clone());
        self.deriving = true;
        cx.notify();

        let data = self.data.clone();
        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let derived = scope::derive(&data.table, data.base, &next, from)
                .map(|table| data.with_table(table, data.base + from));

            timing::report(format_args!(
                "evaluate {} calculated columns over {} rows with their statistics: {:.1} ms",
                next.len() - from,
                data.table.rows(),
                timing::ms(start.elapsed()),
            ));
            derived
        });

        cx.spawn(async move |this, cx| {
            let derived = job.await;

            this.update(cx, |this, cx| match derived {
                Ok(dataset) => this.derived(dataset, change, from, cx),
                Err(problem) => {
                    eprintln!("the calculated columns could not be evaluated: {problem:?}");
                    this.calculated = previous;
                    this.deriving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();

        Ok(())
    }

    fn derived(&mut self, dataset: Dataset, change: Change, from: usize, cx: &mut Context<Self>) {
        let changed = dataset.base + from;

        self.data = Arc::new(dataset);
        self.deriving = false;
        if let Change::Delete(index) = change {
            self.forget(self.data.base + index, cx);
        }

        self.summaries.clear();
        self.apply_scope(cx);
        self.revision += 1;
        self.refresh(cx);

        if self.sort.is_some_and(|(column, _)| column >= changed) {
            self.order_by(cx);
        }
        if !self.filter.text.is_empty() {
            self.refilter(cx);
        }

        cx.notify();
    }

    fn forget(&mut self, gone: usize, cx: &mut Context<Self>) {
        let shift = |column: &mut usize| {
            if *column > gone {
                *column -= 1;
            }
        };

        for plot in &mut self.plots {
            if plot.axes.columns().0 == gone || plot.axes.columns().1 == gone {
                plot.axes = plot.defaults;
                plot.lasso.clear();
            } else {
                shift(&mut plot.axes.x.column);
                shift(&mut plot.axes.y.column);
            }
        }

        if let Some(histogram) = self.histogram.as_mut() {
            if histogram.column == gone {
                histogram.column = histogram.defaults;
                histogram.range = None;
            } else {
                shift(&mut histogram.column);
            }
        }

        match self.sort.as_mut() {
            Some((column, _)) if *column == gone => {
                self.sort = None;
                self.order = None;
                self.order_request += 1;
                self.relist(cx);
            }
            Some((column, _)) => shift(column),
            None => {}
        }
    }
}
