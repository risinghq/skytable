//! Text tables: ECSV, whose header declares each column, and plain CSV, whose
//! column types are read from the values. As with FITS, only numeric columns are
//! kept.

use csv::{ByteRecord, ReaderBuilder, Trim};
use yaml_rust2::{Yaml, YamlLoader};

use crate::fits::{Document, ReadError};
use crate::table::{Column, Data, Precision, Table, Width};
use crate::votable::{lowest, unique};

const ECSV: &[u8] = b"# %ECSV";

pub fn read_bytes(bytes: &[u8]) -> Result<Document, ReadError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let (header, body) = split_comments(bytes);

    let table = if header.starts_with(ECSV) {
        ecsv(header, body)?
    } else {
        plain(header, body)?
    };

    Ok(Document {
        table,
        truncated: false,
    })
}

/// Splits the leading `#` and blank lines from the rest.
fn split_comments(bytes: &[u8]) -> (&[u8], &[u8]) {
    let end = bytes
        .split_inclusive(|&byte| byte == b'\n')
        .take_while(|line| line.starts_with(b"#") || line.trim_ascii().is_empty())
        .map(<[u8]>::len)
        .sum();

    bytes.split_at(end)
}

struct Rows {
    names: Vec<String>,
    records: Vec<ByteRecord>,
}

impl Rows {
    fn read(header: &[u8], body: &[u8], delimiter: u8, trim: Trim) -> Result<Self, ReadError> {
        let skipped = header.iter().filter(|&&byte| byte == b'\n').count() as u64;
        let ragged = |error: csv::Error| ReadError::Ragged {
            line: skipped + error.position().map_or(1, csv::Position::line),
        };

        let mut reader = ReaderBuilder::new()
            .delimiter(delimiter)
            .trim(trim)
            .from_reader(body);
        let names = reader
            .byte_headers()
            .map_err(ragged)?
            .iter()
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect();
        let records = reader
            .byte_records()
            .collect::<Result<Vec<_>, _>>()
            .map_err(ragged)?;

        Ok(Self { names, records })
    }

    fn cells(&self, column: usize) -> impl Iterator<Item = &str> {
        self.records.iter().map(move |record| {
            let cell = record.get(column).unwrap_or_default();

            std::str::from_utf8(cell).unwrap_or("?")
        })
    }

    fn table(&self, columns: Vec<Column>) -> Result<Table, ReadError> {
        if columns.is_empty() {
            return Err(ReadError::NoNumbers);
        }

        Table::new(self.records.len(), unique(columns)).map_err(|e| ReadError::Ecsv(e.to_string()))
    }
}

fn plain(header: &[u8], body: &[u8]) -> Result<Table, ReadError> {
    let delimiter = delimiter(body);
    let rows = Rows::read(header, body, delimiter, Trim::All)?;
    // Spreadsheets that separate fields with `;` write decimals with a comma.
    let comma_decimals = delimiter == b';';

    let columns = rows
        .names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let data = inferred(&rows, index, comma_decimals)?;
            let name = match name.is_empty() {
                true => format!("col{}", index + 1),
                false => name.clone(),
            };

            Some(Column {
                name,
                unit: None,
                data,
            })
        })
        .collect();

    rows.table(columns)
}

/// The separator that appears most in the first line, outside quotes.
fn delimiter(body: &[u8]) -> u8 {
    let mut quoted = false;
    let mut counts = [(b',', 0), (b';', 0), (b'\t', 0)];

    for &byte in body.iter().take_while(|&&byte| byte != b'\n') {
        quoted ^= byte == b'"';

        if let Some((_, count)) = counts.iter_mut().find(|(wanted, _)| *wanted == byte)
            && !quoted
        {
            *count += 1;
        }
    }

    counts
        .into_iter()
        .rev()
        .max_by_key(|&(_, count)| count)
        .map_or(b',', |(byte, _)| byte)
}

fn missing(cell: &str) -> bool {
    ["", "nan", "null", "na", "n/a", "--"]
        .iter()
        .any(|word| cell.eq_ignore_ascii_case(word))
}

/// The narrowest of integer, unsigned and real that holds every value, or None
/// for a column of text.
fn inferred(rows: &Rows, column: usize, comma_decimals: bool) -> Option<Data> {
    let present = || rows.cells(column).filter(|cell| !missing(cell));

    if !rows.records.is_empty() && present().next().is_none() {
        return None;
    }

    if !rows.records.is_empty() && present().all(|cell| cell.parse::<i64>().is_ok()) {
        return Some(integers(rows.cells(column), Width::I64));
    }

    if !rows.records.is_empty() && present().all(|cell| cell.parse::<u64>().is_ok()) {
        return Some(unsigned(rows.cells(column)));
    }

    let values = rows
        .cells(column)
        .map(|cell| match missing(cell) {
            true => Some(f64::NAN),
            false if comma_decimals => cell.replacen(',', ".", 1).parse().ok(),
            false => cell.parse().ok(),
        })
        .collect::<Option<Vec<f64>>>()?;

    Some(Data::Real {
        values,
        precision: Precision::Double,
    })
}

fn integers<'a>(cells: impl Iterator<Item = &'a str>, width: Width) -> Data {
    let parsed: Vec<Option<i64>> = cells.map(|cell| cell.parse().ok()).collect();
    let null = parsed.contains(&None).then(|| lowest(width));

    Data::Integer {
        values: parsed
            .into_iter()
            .map(|value| value.or(null).unwrap_or_default())
            .collect(),
        null,
        width,
    }
}

fn unsigned<'a>(cells: impl Iterator<Item = &'a str>) -> Data {
    let parsed: Vec<Option<u64>> = cells.map(|cell| cell.parse().ok()).collect();
    let null = parsed.contains(&None).then_some(u64::MAX);

    Data::Unsigned {
        values: parsed
            .into_iter()
            .map(|value| value.or(null).unwrap_or_default())
            .collect(),
        null,
    }
}

/// https://github.com/astropy/astropy-APEs/blob/main/APE6.rst
fn ecsv(header: &[u8], body: &[u8]) -> Result<Table, ReadError> {
    let invalid = |reason: &str| ReadError::Ecsv(reason.to_owned());

    let yaml: String = String::from_utf8_lossy(header)
        .lines()
        .skip(1)
        .filter_map(|line| line.strip_prefix('#'))
        .map(|line| format!("{}\n", line.strip_prefix(' ').unwrap_or(line)))
        .collect();
    let documents = YamlLoader::load_from_str(&yaml).map_err(|e| ReadError::Ecsv(e.to_string()))?;
    let document = documents.first().ok_or_else(|| invalid("no header"))?;

    let delimiter = match document["delimiter"].as_str() {
        None => b' ',
        Some(",") => b',',
        Some(" ") => b' ',
        Some(_) => return Err(invalid("the delimiter is neither a space nor a comma")),
    };
    let declared = document["datatype"]
        .as_vec()
        .ok_or_else(|| invalid("no datatype list"))?;

    let rows = Rows::read(header, body, delimiter, Trim::None)?;
    if rows.names.len() != declared.len() {
        return Err(invalid("the header and the rows differ in columns"));
    }

    let columns = declared
        .iter()
        .enumerate()
        .filter_map(|(index, column)| declared_column(column, &rows, index))
        .collect();

    rows.table(columns)
}

/// None for a column that is not a number: text, booleans and arrays, which are
/// stored as strings with a `subtype`.
fn declared_column(column: &Yaml, rows: &Rows, index: usize) -> Option<Column> {
    let cells = rows.cells(index);
    let real = |cells: &mut dyn Iterator<Item = &str>, precision| Data::Real {
        values: cells.map(|cell| cell.parse().unwrap_or(f64::NAN)).collect(),
        precision,
    };
    let mut cells = cells;

    let data = match column["datatype"].as_str()? {
        "int8" => integers(cells, Width::I8),
        "uint8" => integers(cells, Width::U8),
        "int16" => integers(cells, Width::I16),
        "uint16" => integers(cells, Width::U16),
        "int32" => integers(cells, Width::I32),
        "uint32" => integers(cells, Width::U32),
        "int64" => integers(cells, Width::I64),
        "uint64" => unsigned(cells),
        "float16" | "float32" => real(&mut cells, Precision::Single),
        "float64" | "float128" => real(&mut cells, Precision::Double),
        _ => return None,
    };

    Some(Column {
        name: rows.names[index].clone(),
        unit: column["unit"].as_str().map(str::to_owned),
        data,
    })
}
