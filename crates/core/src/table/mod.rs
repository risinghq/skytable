mod cell;
mod order;
mod stats;
mod unit;

use std::borrow::Cow;
use std::sync::Arc;

use rayon::prelude::*;

use crate::select::Selection;

pub use cell::rounded;
pub use order::{Direction, sort, visible};
pub use stats::{Integer, Stats};
pub use unit::readable_unit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
}

impl Width {
    pub fn holds(self, value: i64) -> bool {
        match self {
            Width::I8 => i8::try_from(value).is_ok(),
            Width::U8 => u8::try_from(value).is_ok(),
            Width::I16 => i16::try_from(value).is_ok(),
            Width::U16 => u16::try_from(value).is_ok(),
            Width::I32 => i32::try_from(value).is_ok(),
            Width::U32 => u32::try_from(value).is_ok(),
            Width::I64 => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Real {
        values: Vec<f64>,
        precision: Precision,
    },
    Integer {
        values: Vec<i64>,
        null: Option<i64>,
        width: Width,
    },
    Unsigned {
        values: Vec<u64>,
        null: Option<u64>,
    },
}

impl Data {
    pub fn len(&self) -> usize {
        match self {
            Data::Real { values, .. } => values.len(),
            Data::Integer { values, .. } => values.len(),
            Data::Unsigned { values, .. } => values.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn take(&self, rows: &[u32]) -> Data {
        match self {
            Data::Real { values, precision } => Data::Real {
                values: pick(values, rows),
                precision: *precision,
            },
            Data::Integer {
                values,
                null,
                width,
            } => Data::Integer {
                values: pick(values, rows),
                null: *null,
                width: *width,
            },
            Data::Unsigned { values, null } => Data::Unsigned {
                values: pick(values, rows),
                null: *null,
            },
        }
    }
}

fn pick<T: Copy + Send + Sync>(values: &[T], rows: &[u32]) -> Vec<T> {
    rows.par_iter().map(|&row| values[row as usize]).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub unit: Option<String>,
    pub data: Data,
}

impl Column {
    pub fn reals(&self) -> Option<&[f64]> {
        match &self.data {
            Data::Real { values, .. } => Some(values),
            Data::Integer { .. } | Data::Unsigned { .. } => None,
        }
    }

    pub fn values(&self) -> Cow<'_, [f64]> {
        match &self.data {
            Data::Real { values, .. } => Cow::Borrowed(values),
            Data::Integer { values, null, .. } => Cow::Owned(as_reals(values, *null)),
            Data::Unsigned { values, null } => Cow::Owned(as_reals(values, *null)),
        }
    }

    pub fn is_missing(&self, row: usize) -> bool {
        match &self.data {
            Data::Real { values, .. } => !values[row].is_finite(),
            Data::Integer { values, null, .. } => Some(values[row]) == *null,
            Data::Unsigned { values, null } => Some(values[row]) == *null,
        }
    }

    pub fn cell(&self, row: usize) -> Option<String> {
        if self.is_missing(row) {
            return None;
        }

        Some(match &self.data {
            Data::Real { values, precision } => cell::real(values[row], *precision),
            Data::Integer { values, .. } => values[row].to_string(),
            Data::Unsigned { values, .. } => values[row].to_string(),
        })
    }

    pub fn stats(&self) -> Stats {
        self.stats_within(None)
    }

    pub fn stats_within(&self, selection: Option<&Selection>) -> Stats {
        let mask = selection.map(Selection::mask);

        match &self.data {
            Data::Real { values, .. } => Stats::of_reals(values, mask),
            Data::Integer { values, null, .. } => Stats::of_integers(values, *null, mask),
            Data::Unsigned { values, null } => Stats::of_integers(values, *null, mask),
        }
    }

    pub fn shown_unit(&self) -> Option<String> {
        self.unit
            .as_deref()
            .map(readable_unit)
            .filter(|unit| !unit.is_empty())
    }

    pub fn label(&self) -> String {
        match self.shown_unit() {
            Some(unit) => format!("{} ({unit})", self.name),
            None => self.name.clone(),
        }
    }
}

fn as_reals<T: Integer>(values: &[T], null: Option<T>) -> Vec<f64> {
    values
        .par_iter()
        .map(|&value| {
            if Some(value) == null {
                f64::NAN
            } else {
                value.to_f64()
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    rows: usize,
    columns: Vec<Arc<Column>>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TableError {
    #[error("column {name} has {found} rows, the table has {rows}")]
    Length {
        name: String,
        found: usize,
        rows: usize,
    },

    #[error("the table already has a column named {0}")]
    Duplicate(String),
}

impl Table {
    pub fn new(rows: usize, columns: Vec<Column>) -> Result<Self, TableError> {
        if let Some(column) = columns.iter().find(|c| c.data.len() != rows) {
            return Err(TableError::Length {
                name: column.name.clone(),
                found: column.data.len(),
                rows,
            });
        }

        Ok(Self {
            rows,
            columns: columns.into_iter().map(Arc::new).collect(),
        })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn columns(&self) -> &[Arc<Column>] {
        &self.columns
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.position(name)
            .map(|index| self.columns[index].as_ref())
    }

    pub fn push(&mut self, column: Column) -> Result<(), TableError> {
        if column.data.len() != self.rows {
            return Err(TableError::Length {
                name: column.name,
                found: column.data.len(),
                rows: self.rows,
            });
        }

        if self.position(&column.name).is_some() {
            return Err(TableError::Duplicate(column.name));
        }

        self.columns.push(Arc::new(column));
        Ok(())
    }

    pub fn take(&self, rows: &[u32]) -> Table {
        let columns = self
            .columns
            .par_iter()
            .map(|column| {
                Arc::new(Column {
                    name: column.name.clone(),
                    unit: column.unit.clone(),
                    data: column.data.take(rows),
                })
            })
            .collect();

        Table {
            rows: rows.len(),
            columns,
        }
    }

    pub fn truncate(&mut self, columns: usize) {
        self.columns.truncate(columns);
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn stats(&self, selection: Option<&Selection>) -> Vec<Stats> {
        self.columns
            .par_iter()
            .map(|column| column.stats_within(selection))
            .collect()
    }
}
