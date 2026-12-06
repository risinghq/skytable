use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::{Axes, Scale, View, period, unwrap};
use skytable_core::select::Selection;

use super::Dataset;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Source {
    pub data: Arc<Dataset>,
    pub filter: Option<Arc<Selection>>,
    pub revision: u64,
}

pub struct Values {
    pub id: u64,
    pub revision: u64,
    pub column: usize,
    pub values: Vec<f64>,
    pub hidden: usize,
    pub label: String,
    pub period: Option<f64>,
    pub fit: Scale,
}

impl Values {
    pub fn new(source: &Source, column: usize) -> Self {
        let from = &source.data.table.columns()[column];
        let mut plain = from.values().into_owned();

        let hidden = match &source.filter {
            Some(filter) => {
                for (value, &shown) in plain.iter_mut().zip(filter.mask()) {
                    if !shown {
                        *value = f64::NAN;
                    }
                }
                plain.len() - filter.count()
            }
            None => 0,
        };

        let period = period(from);
        let values = period
            .and_then(|period| unwrap(&plain, period))
            .unwrap_or(plain);
        let fit = Scale::fit(&values);

        Self {
            id: next_id(),
            revision: source.revision,
            column,
            values,
            hidden,
            label: from.label(),
            period,
            fit,
        }
    }

    pub fn shows(&self, column: usize, revision: u64) -> bool {
        (self.column, self.revision) == (column, revision)
    }
}

pub struct Series {
    pub id: u64,
    pub x: Values,
    pub y: Values,
}

impl Series {
    pub fn new(source: &Source, axes: Axes) -> Self {
        Self {
            id: next_id(),
            x: Values::new(source, axes.x.column),
            y: Values::new(source, axes.y.column),
        }
    }

    pub fn draws(&self, axes: Axes, revision: u64) -> bool {
        self.x.shows(axes.x.column, revision) && self.y.shows(axes.y.column, revision)
    }

    pub fn full(&self, axes: Axes) -> View {
        let x = if axes.x.inverted {
            self.x.fit.reversed()
        } else {
            self.x.fit
        };
        let y = if axes.y.inverted {
            self.y.fit
        } else {
            self.y.fit.reversed()
        };

        View { x, y }
    }
}

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}
