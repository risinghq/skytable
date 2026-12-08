use std::io::Cursor;
use std::path::Path;

use fitsrs::card::Value;
use fitsrs::hdu::HDU;
use fitsrs::hdu::data::bintable::ColumnId;
use fitsrs::hdu::header::Header;
use fitsrs::hdu::header::extension::bintable::BinTable;
use fitsrs::{DataValue, Fits};

use super::form::{self, Form, SIGN_BIT};
use crate::table::{Column, Data, Precision, Table, Width};
use crate::votable;

const UNSIGNED_ZERO: f64 = SIGN_BIT as f64;
const MAX_INTEGER_ZERO: f64 = 4_294_967_296.0;
const MAX_FIELDS: usize = 999;

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("the file is not valid FITS: {0}")]
    Fits(String),

    #[error("the file holds no binary table")]
    NoTable,

    #[error("the file is not a valid VOTable: {0}")]
    VoTable(String),

    #[error("the VOTable stores its rows as {0}, and only TABLEDATA is read")]
    Serialization(String),

    #[error("the file is not valid ECSV: {0}")]
    Ecsv(String),

    #[error("line {line} does not have as many fields as the header")]
    Ragged { line: u64 },

    #[error("the file has no numeric column")]
    NoNumbers,

    #[error("the table header describes {rows} rows of {width} bytes, more than the file holds")]
    TooLarge { rows: usize, width: usize },

    #[error("the table header describes {count} columns, more than the 999 FITS allows")]
    TooManyColumns { count: usize },

    #[error("the table has {found} values in column {name}, it should have {rows}")]
    Short {
        name: String,
        found: usize,
        rows: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub table: Table,
    pub truncated: bool,
}

pub fn read_path(path: &Path) -> Result<Document, ReadError> {
    read_bytes(&std::fs::read(path)?)
}

pub fn read_bytes(bytes: &[u8]) -> Result<Document, ReadError> {
    let size = bytes.len();
    let mut fits = Fits::from_reader(Cursor::new(bytes));
    let mut truncated = false;

    while let Some(hdu) = fits.next() {
        let hdu = match hdu.map_err(|e| ReadError::Fits(e.to_string()))? {
            HDU::XBinaryTable(hdu) => hdu,
            HDU::Primary(primary) => {
                let start = primary.get_data_unit_byte_offset() as usize;
                let length = integer(primary.get_header(), "NAXIS1")
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);

                truncated |= bytes
                    .get(start..start.saturating_add(length))
                    .is_some_and(votable::truncated);
                continue;
            }
            HDU::XImage(_) | HDU::XASCIITable(_) => continue,
        };

        let header = hdu.get_header();
        let rows = header.get_xtension().get_num_rows();
        check_header(header, size)?;

        let mut fields = fields(header);
        for field in &mut fields {
            field.reserve(rows);
        }

        let kept: Vec<ColumnId> = fields
            .iter()
            .enumerate()
            .filter(|(_, field)| !matches!(field, Field::Skipped))
            .map(|(index, _)| ColumnId::Index(index))
            .collect();

        if !kept.is_empty() {
            let mut data = fits.get_data(&hdu).table_data();
            data.select_fields(&kept);

            for value in data {
                push(&mut fields, value);
            }
        }

        let table = finish(rows, fields)?;
        return Ok(Document { table, truncated });
    }

    Err(ReadError::NoTable)
}

enum Field {
    Skipped,
    Integer {
        column: Column,
        values: Vec<i64>,
        zero: i64,
        null: Option<i64>,
        width: Width,
    },
    Unsigned {
        column: Column,
        values: Vec<u64>,
        null: Option<i64>,
    },
    Real {
        column: Column,
        values: Vec<f64>,
        scale: f64,
        zero: f64,
        null: Option<i64>,
        precision: Precision,
    },
}

impl Field {
    fn reserve(&mut self, rows: usize) {
        match self {
            Field::Skipped => {}
            Field::Integer { values, .. } => values.reserve_exact(rows),
            Field::Unsigned { values, .. } => values.reserve_exact(rows),
            Field::Real { values, .. } => values.reserve_exact(rows),
        }
    }
}

fn fields(header: &Header<BinTable>) -> Vec<Field> {
    let count = header.get_xtension().get_num_cols();

    (1..=count)
        .map(|n| {
            let Some(form) = text(header, &format!("TFORM{n}")).and_then(|t| Form::parse(&t))
            else {
                return Field::Skipped;
            };
            if form.repeat != 1 || !(form.is_integer() || form.is_real()) {
                return Field::Skipped;
            }

            let column = Column {
                name: text(header, &format!("TTYPE{n}")).unwrap_or_else(|| format!("col{n}")),
                unit: text(header, &format!("TUNIT{n}")).filter(|u| !u.is_empty()),
                data: Data::Real {
                    values: Vec::new(),
                    precision: Precision::Double,
                },
            };

            let null = integer(header, &format!("TNULL{n}")).filter(|_| form.is_integer());
            let scale = real(header, &format!("TSCAL{n}")).unwrap_or(1.0);
            let zero = real(header, &format!("TZERO{n}")).unwrap_or(0.0);

            let exact = form.is_integer() && scale == 1.0;

            if exact && form.code == 'K' && zero == UNSIGNED_ZERO {
                return Field::Unsigned {
                    column,
                    values: Vec::new(),
                    null,
                };
            }

            if exact && shifts_exactly(form, zero) {
                return Field::Integer {
                    column,
                    values: Vec::new(),
                    zero: zero as i64,
                    null,
                    width: form::width(form.code, zero as i64),
                };
            }

            let precision = if form.code == 'E' && scale == 1.0 && zero == 0.0 {
                Precision::Single
            } else {
                Precision::Double
            };

            Field::Real {
                column,
                values: Vec::new(),
                scale,
                zero,
                null,
                precision,
            }
        })
        .collect()
}

fn shifts_exactly(form: Form, zero: f64) -> bool {
    if form.code == 'K' {
        return zero == 0.0;
    }

    zero.fract() == 0.0 && zero.abs() <= MAX_INTEGER_ZERO
}

fn check_header(header: &Header<BinTable>, size: usize) -> Result<(), ReadError> {
    let count = header.get_xtension().get_num_cols();
    if count > MAX_FIELDS {
        return Err(ReadError::TooManyColumns { count });
    }

    let rows = header.get_xtension().get_num_rows();
    let width = integer(header, "NAXIS1")
        .and_then(|w| usize::try_from(w).ok())
        .unwrap_or(0);
    if width.checked_mul(rows).is_none_or(|bytes| bytes > size) {
        return Err(ReadError::TooLarge { rows, width });
    }

    Ok(())
}

fn push(fields: &mut [Field], value: DataValue) {
    let (index, number) = match value {
        DataValue::UnsignedByte { value, column, .. } => (column, Number::Integer(value.into())),
        DataValue::Short { value, column, .. } => (column, Number::Integer(value.into())),
        DataValue::Integer { value, column, .. } => (column, Number::Integer(value.into())),
        DataValue::Long { value, column, .. } => (column, Number::Integer(value)),
        DataValue::Float { value, column, .. } => (column, Number::Real(value.into())),
        DataValue::Double { value, column, .. } => (column, Number::Real(value)),
        _ => return,
    };

    let ColumnId::Index(index) = index else {
        return;
    };

    match (&mut fields[index], number) {
        (Field::Integer { values, zero, .. }, Number::Integer(n)) => values.push(n + *zero),
        (Field::Unsigned { values, .. }, Number::Integer(n)) => {
            values.push(n as u64 ^ SIGN_BIT);
        }
        (
            Field::Real {
                values,
                scale,
                zero,
                null,
                ..
            },
            number,
        ) => {
            let value = match number {
                Number::Integer(n) if Some(n) == *null => f64::NAN,
                Number::Integer(n) => n as f64 * *scale + *zero,
                Number::Real(x) => x * *scale + *zero,
            };

            values.push(value);
        }
        _ => {}
    }
}

enum Number {
    Integer(i64),
    Real(f64),
}

fn finish(rows: usize, fields: Vec<Field>) -> Result<Table, ReadError> {
    let mut columns = Vec::new();

    for field in fields {
        let column = match field {
            Field::Skipped => continue,
            Field::Integer {
                column,
                values,
                zero,
                null,
                width,
            } => Column {
                data: Data::Integer {
                    values,
                    null: null.map(|n| n + zero),
                    width,
                },
                ..column
            },
            Field::Unsigned {
                column,
                values,
                null,
            } => Column {
                data: Data::Unsigned {
                    values,
                    null: null.map(|n| n as u64 ^ SIGN_BIT),
                },
                ..column
            },
            Field::Real {
                column,
                values,
                precision,
                ..
            } => Column {
                data: Data::Real { values, precision },
                ..column
            },
        };

        if column.data.len() != rows {
            return Err(ReadError::Short {
                name: column.name,
                found: column.data.len(),
                rows,
            });
        }

        columns.push(column);
    }

    Ok(Table::new(rows, columns).expect("every column has the table's row count"))
}

fn text<X>(header: &Header<X>, key: &str) -> Option<String> {
    match header.get(key)? {
        Value::String { value, .. } => Some(value.trim_end().to_string()),
        _ => None,
    }
}

fn integer<X>(header: &Header<X>, key: &str) -> Option<i64> {
    match header.get(key)? {
        Value::Integer { value, .. } => Some(*value),
        _ => None,
    }
}

fn real<X>(header: &Header<X>, key: &str) -> Option<f64> {
    match header.get(key)? {
        Value::Integer { value, .. } => Some(*value as f64),
        Value::Float { value, .. } => Some(*value),
        _ => None,
    }
}
