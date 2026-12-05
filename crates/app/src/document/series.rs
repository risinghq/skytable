use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::{Axes, Axis, Scale, View, period, unwrap};
use skytable_core::table::Table;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Values {
    pub column: usize,
    pub values: Vec<f64>,
    pub label: String,
    pub period: Option<f64>,
    pub fit: Scale,
}

pub struct Series {
    pub id: u64,
    pub x: Values,
    pub y: Values,
}

impl Series {
    pub fn new(table: &Table, axes: Axes) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            x: values(table, axes.x),
            y: values(table, axes.y),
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

fn values(table: &Table, axis: Axis) -> Values {
    let column = &table.columns()[axis.column];
    let plain = column.values();

    let period = period(column);
    let values = period
        .and_then(|period| unwrap(&plain, period))
        .unwrap_or_else(|| plain.into_owned());
    let fit = Scale::fit(&values);

    Values {
        column: axis.column,
        values,
        label: column.label(),
        period,
        fit,
    }
}
