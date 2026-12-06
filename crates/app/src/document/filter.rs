use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context};
use skytable_core::select::Selection;
use skytable_core::table::Stats;
use skytable_expr::Error;

use super::Document;
use super::scope::{self, Problem};
use crate::timing;

#[derive(Default)]
pub struct Filter {
    pub text: String,
    pub active: bool,
    pub passed: Option<Arc<Selection>>,
    pub stats: Option<Arc<Vec<Stats>>>,
    pub pending: bool,
    request: u64,
}

impl Filter {
    pub fn shown(&self) -> Option<&Arc<Selection>> {
        self.passed.as_ref().filter(|_| self.active)
    }
}

impl Document {
    pub fn set_filter(&mut self, text: &str, cx: &mut Context<Self>) -> Result<(), Problem> {
        if self.deriving {
            return Err(Problem::Busy);
        }

        let text = text.trim();
        if text.is_empty() {
            let request = self.filter.request + 1;
            self.filter = Filter {
                request,
                ..Filter::default()
            };
            self.filtered(cx);
            return Ok(());
        }

        scope::check_filter(&self.data.table, text).map_err(Problem::Expression)?;

        self.filter.text = text.into();
        self.filter.active = true;
        self.refilter(cx);
        Ok(())
    }

    pub fn set_filter_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.filter.active == active || self.filter.text.is_empty() {
            return;
        }

        self.filter.active = active;
        self.filtered(cx);
    }

    pub fn filtered_rows(&self) -> usize {
        self.filter
            .shown()
            .map_or_else(|| self.total(), |passed| passed.count())
    }

    pub(super) fn refilter(&mut self, cx: &mut Context<Self>) {
        self.filter.request += 1;
        self.filter.pending = true;
        cx.notify();

        let request = self.filter.request;
        let data = self.data.clone();
        let text = self.filter.text.clone();

        let job = cx.background_spawn(async move {
            let start = Instant::now();
            let passed = scope::filter(&data.table, &text)?;
            let evaluated = start.elapsed();
            let stats = data.table.stats(Some(&passed));

            timing::report(format_args!(
                "filter {} rows by {text:?}: {:.1} ms, statistics of the {} that pass: {:.1} ms",
                data.table.rows(),
                timing::ms(evaluated),
                passed.count(),
                timing::ms(start.elapsed() - evaluated),
            ));
            Ok::<_, Error>((passed, stats))
        });

        cx.spawn(async move |this, cx| {
            let result = job.await;

            this.update(cx, |this, cx| {
                if this.filter.request != request {
                    return;
                }

                this.filter.pending = false;
                match result {
                    Ok((passed, stats)) => {
                        this.filter.passed = Some(Arc::new(passed));
                        this.filter.stats = Some(Arc::new(stats));
                    }
                    Err(error) => {
                        eprintln!("the filter could not be evaluated: {error}");
                        this.filter = Filter {
                            request,
                            ..Filter::default()
                        };
                    }
                }

                this.filtered(cx);
                timing::start("frame after filtering");
            })
            .ok();
        })
        .detach();
    }

    fn filtered(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        self.refresh(cx);
        self.apply_selection(cx);
        self.relist(cx);
        cx.notify();
    }
}
