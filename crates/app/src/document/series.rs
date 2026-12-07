use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::{Axes, Scale, View, period, unwrap};
use skytable_core::select::Selection;

use super::Dataset;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Source {
    pub data: Arc<Dataset>,
    pub rows: Option<Arc<Selection>>,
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
    pub full: Scale,
    pub central: Scale,
}

impl Values {
    pub fn new(source: &Source, column: usize) -> Self {
        let from = &source.data.table.columns()[column];
        let mut plain = from.values().into_owned();

        let hidden = match &source.rows {
            Some(rows) => {
                for (value, &shown) in plain.iter_mut().zip(rows.mask()) {
                    if !shown {
                        *value = f64::NAN;
                    }
                }
                plain.len() - rows.count()
            }
            None => 0,
        };

        let period = period(from);
        let values = period
            .and_then(|period| unwrap(&plain, period))
            .unwrap_or(plain);
        let full = Scale::fit(&values);
        let central = Scale::fit_central(&values);

        Self {
            id: next_id(),
            revision: source.revision,
            column,
            values,
            hidden,
            label: from.label(),
            period,
            full,
            central,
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
        oriented(axes, self.x.full, self.y.full)
    }

    pub fn central(&self, axes: Axes) -> View {
        oriented(axes, self.x.central, self.y.central)
    }
}

fn oriented(axes: Axes, x: Scale, y: Scale) -> View {
    View {
        x: if axes.x.inverted { x.reversed() } else { x },
        y: if axes.y.inverted { y } else { y.reversed() },
    }
}

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}
