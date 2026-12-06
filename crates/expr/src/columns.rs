use crate::error::ErrorKind;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Column<'a> {
    Real(&'a [f64]),
    Integer {
        values: &'a [i64],
        null: Option<i64>,
    },
    Unsigned {
        values: &'a [u64],
        null: Option<u64>,
    },
    Logical(&'a [bool]),
}

impl Column<'_> {
    pub fn len(&self) -> usize {
        match self {
            Column::Real(values) => values.len(),
            Column::Integer { values, .. } => values.len(),
            Column::Unsigned { values, .. } => values.len(),
            Column::Logical(values) => values.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ColumnsError {
    #[error("column {name} has {found} rows, expected {rows}")]
    Length {
        name: String,
        found: usize,
        rows: usize,
    },

    #[error("column {0} is already present")]
    Duplicate(String),
}

#[derive(Debug, Clone, Default)]
pub struct Columns<'a> {
    rows: usize,
    entries: Vec<(String, Column<'a>)>,
}

impl<'a> Columns<'a> {
    pub fn new(rows: usize) -> Self {
        Self {
            rows,
            entries: Vec::new(),
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn insert(
        &mut self,
        name: impl Into<String>,
        column: Column<'a>,
    ) -> Result<(), ColumnsError> {
        let name = name.into();

        if column.len() != self.rows {
            return Err(ColumnsError::Length {
                name,
                found: column.len(),
                rows: self.rows,
            });
        }

        if self.entries.iter().any(|(present, _)| *present == name) {
            return Err(ColumnsError::Duplicate(name));
        }

        self.entries.push((name, column));
        Ok(())
    }

    pub(crate) fn find(&self, name: &str) -> Result<Column<'a>, ErrorKind> {
        if let Some((_, column)) = self.entries.iter().find(|(present, _)| present == name) {
            return Ok(*column);
        }

        let lower = name.to_lowercase();
        let matches: Vec<&(String, Column<'a>)> = self
            .entries
            .iter()
            .filter(|(present, _)| present.to_lowercase() == lower)
            .collect();

        match matches.as_slice() {
            [] => Err(ErrorKind::UnknownColumn(name.to_owned())),
            [(_, column)] => Ok(*column),
            _ => Err(ErrorKind::AmbiguousColumn {
                name: name.to_owned(),
                matches: matches.iter().map(|(present, _)| present.clone()).collect(),
            }),
        }
    }
}
