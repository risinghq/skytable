use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::{Axes, Scale, View, period, unwrap};
use skytable_core::table::Table;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Values {
    pub id: u64,
    pub column: usize,
    pub values: Vec<f64>,
    pub label: String,
    pub period: Option<f64>,
    pub fit: Scale,
}

impl Values {
    pub fn new(table: &Table, column: usize) -> Self {
        let source = &table.columns()[column];
        let plain = source.values();

        let period = period(source);
        let values = period
            .and_then(|period| unwrap(&plain, period))
            .unwrap_or_else(|| plain.into_owned());
        let fit = Scale::fit(&values);

        Self {
            id: next_id(),
            column,
            values,
            label: source.label(),
            period,
            fit,
        }
    }
}

pub struct Series {
    pub id: u64,
    pub x: Values,
    pub y: Values,
}

impl Series {
    pub fn new(table: &Table, axes: Axes) -> Self {
        Self {
            id: next_id(),
            x: Values::new(table, axes.x.column),
            y: Values::new(table, axes.y.column),
        }
    }

    pub fn draws(&self, axes: Axes) -> bool {
        (self.x.column, self.y.column) == axes.columns()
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
