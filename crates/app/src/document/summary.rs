use std::sync::Arc;
use std::time::Instant;

use gpui::{AppContext, Context};
use skytable_core::select::Selection;
use skytable_core::table::Stats;

use super::Document;
use crate::timing;

#[derive(Default)]
pub(super) struct Summaries {
    entries: Vec<Summary>,
}

struct Summary {
    rows: Arc<Selection>,
    stats: Option<Arc<Vec<Stats>>>,
}

impl Summaries {
    fn find(&self, rows: &Arc<Selection>) -> Option<&Summary> {
        self.entries
            .iter()
            .find(|entry| Arc::ptr_eq(&entry.rows, rows))
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

impl Document {
    pub fn stats_of(&self, rows: &Arc<Selection>) -> Option<&Arc<Vec<Stats>>> {
        self.summaries
            .find(rows)
            .and_then(|entry| entry.stats.as_ref())
    }

    fn wanted(&self) -> Vec<Arc<Selection>> {
        let scope = self.scope.iter().filter(|_| self.only_selected);
        let layers = self.layers.iter().map(|layer| &layer.rows);

        scope.chain(layers).cloned().collect()
    }

    pub(super) fn summarise(&mut self, cx: &mut Context<Self>) {
        let wanted = self.wanted();
        self.summaries
            .entries
            .retain(|entry| wanted.iter().any(|rows| Arc::ptr_eq(rows, &entry.rows)));

        for rows in wanted {
            if self.summaries.find(&rows).is_some() {
                continue;
            }

            self.summaries.entries.push(Summary {
                rows: rows.clone(),
                stats: None,
            });

            let data = self.data.clone();
            let job = cx.background_spawn({
                let data = data.clone();
                let rows = rows.clone();

                async move {
                    let start = Instant::now();
                    let stats = data.table.stats(Some(&rows));

                    timing::report(format_args!(
                        "statistics of {} selected rows: {:.1} ms",
                        rows.count(),
                        timing::ms(start.elapsed()),
                    ));
                    Arc::new(stats)
                }
            });

            cx.spawn(async move |this, cx| {
                let stats = job.await;

                this.update(cx, |this, cx| {
                    if !Arc::ptr_eq(&this.data, &data) {
                        return;
                    }

                    let entry = this
                        .summaries
                        .entries
                        .iter_mut()
                        .find(|entry| Arc::ptr_eq(&entry.rows, &rows));
                    if let Some(entry) = entry {
                        entry.stats = Some(stats);
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }
}
