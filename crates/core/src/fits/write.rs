use std::io::{self, Write};

use rayon::prelude::*;

use super::form::{self, SIGN_BIT};
use super::header::{self, Header, TextProblem};
use crate::save;
use crate::table::{Column, Data, Precision, Table, Width};

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("{0}")]
    Io(#[from] io::Error),

    #[error("the name of column {column} cannot be written in a FITS header: {problem}")]
    Name {
        column: String,
        problem: TextProblem,
    },

    #[error("the unit of column {column} cannot be written in a FITS header: {problem}")]
    Unit {
        column: String,
        problem: TextProblem,
    },

    #[error("column {column} holds {value}, which its integer type cannot store")]
    Range { column: String, value: i64 },
}

#[derive(Clone, Copy)]
enum Cell<'a> {
    Single(&'a [f64]),
    Double(&'a [f64]),
    Integer {
        values: &'a [i64],
        zero: i64,
        bytes: usize,
    },
    Unsigned(&'a [u64]),
}

impl Cell<'_> {
    fn bytes(self) -> usize {
        match self {
            Cell::Single(_) => 4,
            Cell::Double(_) | Cell::Unsigned(_) => 8,
            Cell::Integer { bytes, .. } => bytes,
        }
    }

    fn push(self, row: usize, out: &mut Vec<u8>) {
        match self {
            Cell::Single(values) => out.extend_from_slice(&(values[row] as f32).to_be_bytes()),
            Cell::Double(values) => out.extend_from_slice(&values[row].to_be_bytes()),
            Cell::Unsigned(values) => {
                out.extend_from_slice(&(values[row] ^ SIGN_BIT).to_be_bytes())
            }
            Cell::Integer {
                values,
                zero,
                bytes,
            } => {
                let raw = (values[row] - zero).to_be_bytes();
                out.extend_from_slice(&raw[8 - bytes..]);
            }
        }
    }
}

struct Field<'a> {
    column: &'a Column,
    form: char,
    zero: Option<String>,
    null: Option<i64>,
    cell: Cell<'a>,
}

pub fn write(table: &Table, rows: &[usize], out: &mut impl Write) -> Result<(), WriteError> {
    assert!(
        rows.iter().all(|&row| row < table.rows()),
        "every exported row is in the table"
    );

    let fields = table
        .columns()
        .iter()
        .map(|column| field(column))
        .collect::<Result<Vec<_>, _>>()?;

    let width: usize = fields.iter().map(|field| field.cell.bytes()).sum();
    out.write_all(&headers(&fields, width, rows.len()))?;

    let cells: Vec<Cell> = fields.iter().map(|field| field.cell).collect();
    save::chunked(rows, out, |rows, block| {
        block.reserve(rows.len() * width);

        for &row in rows {
            for cell in &cells {
                cell.push(row, block);
            }
        }
    })?;

    out.write_all(&vec![0; header::padding(width * rows.len())])?;

    Ok(())
}

fn field(column: &Column) -> Result<Field<'_>, WriteError> {
    header::check_text(&column.name).map_err(|problem| WriteError::Name {
        column: column.name.clone(),
        problem,
    })?;

    if let Some(unit) = &column.unit {
        header::check_text(unit).map_err(|problem| WriteError::Unit {
            column: column.name.clone(),
            problem,
        })?;
    }

    let field = match &column.data {
        Data::Real {
            values,
            precision: Precision::Single,
        } => Field {
            column,
            form: 'E',
            zero: None,
            null: None,
            cell: Cell::Single(values),
        },
        Data::Real {
            values,
            precision: Precision::Double,
        } => Field {
            column,
            form: 'D',
            zero: None,
            null: None,
            cell: Cell::Double(values),
        },
        Data::Integer {
            values,
            null,
            width,
        } => {
            check_range(column, values, *null, *width)?;
            let stored = form::storage(*width);

            Field {
                column,
                form: stored.code,
                zero: (stored.zero != 0).then(|| stored.zero.to_string()),
                null: null.map(|null| null - stored.zero),
                cell: Cell::Integer {
                    values,
                    zero: stored.zero,
                    bytes: stored.bytes,
                },
            }
        }
        Data::Unsigned { values, null } => Field {
            column,
            form: 'K',
            zero: Some(SIGN_BIT.to_string()),
            null: null.map(|null| (null ^ SIGN_BIT) as i64),
            cell: Cell::Unsigned(values),
        },
    };

    Ok(field)
}

fn check_range(
    column: &Column,
    values: &[i64],
    null: Option<i64>,
    width: Width,
) -> Result<(), WriteError> {
    let outside = values
        .par_iter()
        .copied()
        .chain(null)
        .find_any(|&value| !width.holds(value));

    match outside {
        Some(value) => Err(WriteError::Range {
            column: column.name.clone(),
            value,
        }),
        None => Ok(()),
    }
}

fn headers(fields: &[Field], width: usize, rows: usize) -> Vec<u8> {
    let mut out = Vec::new();

    let mut primary = Header::default();
    primary.logical("SIMPLE", true);
    primary.integer("BITPIX", 8);
    primary.integer("NAXIS", 0);
    primary.logical("EXTEND", true);
    primary.finish(&mut out);

    let mut table = Header::default();
    table.text("XTENSION", "BINTABLE");
    table.integer("BITPIX", 8);
    table.integer("NAXIS", 2);
    table.integer("NAXIS1", width);
    table.integer("NAXIS2", rows);
    table.integer("PCOUNT", 0);
    table.integer("GCOUNT", 1);
    table.integer("TFIELDS", fields.len());

    for (index, field) in fields.iter().enumerate() {
        let n = index + 1;
        table.text(&format!("TTYPE{n}"), &field.column.name);
        table.text(&format!("TFORM{n}"), &field.form.to_string());

        if let Some(unit) = &field.column.unit {
            table.text(&format!("TUNIT{n}"), unit);
        }
        if let Some(null) = field.null {
            table.integer(&format!("TNULL{n}"), null);
        }
        if let Some(zero) = &field.zero {
            table.integer(&format!("TZERO{n}"), zero);
        }
    }

    table.finish(&mut out);
    out
}
