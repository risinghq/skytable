mod stats;

pub use stats::{Integer, Stats};

#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Real(Vec<f64>),
    Integer { values: Vec<i64>, null: Option<i64> },
    Unsigned { values: Vec<u64>, null: Option<u64> },
}

impl Data {
    pub fn len(&self) -> usize {
        match self {
            Data::Real(values) => values.len(),
            Data::Integer { values, .. } => values.len(),
            Data::Unsigned { values, .. } => values.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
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
            Data::Real(values) => Some(values),
            Data::Integer { .. } | Data::Unsigned { .. } => None,
        }
    }

    pub fn stats(&self) -> Stats {
        match &self.data {
            Data::Real(values) => Stats::of_reals(values),
            Data::Integer { values, null } => Stats::of_integers(values, *null),
            Data::Unsigned { values, null } => Stats::of_integers(values, *null),
        }
    }

    pub fn label(&self) -> String {
        match &self.unit {
            Some(unit) => format!("{} ({unit})", self.name),
            None => self.name.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    rows: usize,
    columns: Vec<Column>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TableError {
    #[error("column {name} has {found} rows, the table has {rows}")]
    Length {
        name: String,
        found: usize,
        rows: usize,
    },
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

        Ok(Self { rows, columns })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
    }
}
