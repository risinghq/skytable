use std::io::{self, Write};
use std::sync::Arc;

use crate::save;
use crate::table::{Column, Data, Precision, Table, Width};

#[derive(Clone, Copy)]
enum Cell<'a> {
    Single(&'a [f64]),
    Double(&'a [f64]),
    Integer(&'a [i64], Option<i64>),
    Unsigned(&'a [u64], Option<u64>),
}

impl Cell<'_> {
    fn push(self, row: usize, numbers: &mut Numbers, out: &mut Vec<u8>) {
        match self {
            Cell::Single(values) if values[row].is_finite() => {
                out.extend_from_slice(numbers.real.format_finite(values[row] as f32).as_bytes());
            }
            Cell::Double(values) if values[row].is_finite() => {
                out.extend_from_slice(numbers.real.format_finite(values[row]).as_bytes());
            }
            Cell::Integer(values, null) if Some(values[row]) != null => {
                out.extend_from_slice(numbers.integer.format(values[row]).as_bytes());
            }
            Cell::Unsigned(values, null) if Some(values[row]) != null => {
                out.extend_from_slice(numbers.integer.format(values[row]).as_bytes());
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct Numbers {
    real: ryu::Buffer,
    integer: itoa::Buffer,
}

pub fn write(table: &Table, rows: &[usize], out: &mut impl Write) -> io::Result<()> {
    assert!(
        rows.iter().all(|&row| row < table.rows()),
        "every exported row is in the table"
    );
    assert!(
        rows.is_empty() || !table.columns().is_empty(),
        "a CSV row needs at least one column"
    );

    out.write_all(&header(table.columns())?)?;

    let cells: Vec<Cell> = table.columns().iter().map(|column| cell(column)).collect();
    save::chunked(rows, out, |rows, block| {
        let mut numbers = Numbers::default();

        for &row in rows {
            let start = block.len();

            for (index, cell) in cells.iter().enumerate() {
                if index > 0 {
                    block.push(b',');
                }
                cell.push(row, &mut numbers, block);
            }

            if cells.len() == 1 && block.len() == start {
                block.extend_from_slice(b"\"\"");
            }

            block.push(b'\n');
        }
    })
}

fn cell(column: &Column) -> Cell<'_> {
    match &column.data {
        Data::Real {
            values,
            precision: Precision::Single,
        } => Cell::Single(values),
        Data::Real {
            values,
            precision: Precision::Double,
        } => Cell::Double(values),
        Data::Integer { values, null, .. } => Cell::Integer(values, *null),
        Data::Unsigned { values, null } => Cell::Unsigned(values, *null),
    }
}

fn header(columns: &[Arc<Column>]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();

    writeln!(out, "# %ECSV 1.0")?;
    writeln!(out, "# ---")?;
    writeln!(out, "# delimiter: ','")?;
    writeln!(out, "# datatype:")?;

    for column in columns {
        let name = serde_json::to_string(&column.name).map_err(io::Error::other)?;
        write!(out, "# - {{name: {name}")?;

        if let Some(unit) = &column.unit {
            let unit = serde_json::to_string(unit).map_err(io::Error::other)?;
            write!(out, ", unit: {unit}")?;
        }

        writeln!(out, ", datatype: {}}}", datatype(&column.data))?;
    }

    writeln!(out, "# schema: astropy-2.0")?;

    let mut names = csv::WriterBuilder::new()
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(&mut out);
    names
        .write_record(columns.iter().map(|column| column.name.as_str()))
        .map_err(io::Error::other)?;
    names.flush()?;
    drop(names);

    Ok(out)
}

fn datatype(data: &Data) -> &'static str {
    match data {
        Data::Real {
            precision: Precision::Single,
            ..
        } => "float32",
        Data::Real {
            precision: Precision::Double,
            ..
        } => "float64",
        Data::Integer { width, .. } => match width {
            Width::I8 => "int8",
            Width::U8 => "uint8",
            Width::I16 => "int16",
            Width::U16 => "uint16",
            Width::I32 => "int32",
            Width::U32 => "uint32",
            Width::I64 => "int64",
        },
        Data::Unsigned { .. } => "uint64",
    }
}
