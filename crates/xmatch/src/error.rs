use skytable_core::table::TableError;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("the table has no column named {0}")]
    Column(String),

    #[error("the radius must be a positive number of arcseconds, not {0}")]
    Radius(f64),

    #[error("the match was cancelled")]
    Cancelled,

    #[error("row {row} is outside a table of {rows} rows")]
    Row { row: usize, rows: usize },

    #[error("the joined table would have two columns named {0}")]
    Duplicate(String),

    #[error(transparent)]
    Table(#[from] TableError),
}
