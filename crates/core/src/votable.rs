use std::path::Path;

use roxmltree::{Document as Xml, Node};

use crate::fits::{Document, ReadError};
use crate::table::{Column, Data, Precision, Table, Width};

pub fn read_path(path: &Path) -> Result<Document, ReadError> {
    read_bytes(&std::fs::read(path)?)
}

/// Reads the first table of a VOTable whose rows are inline TABLEDATA, the form
/// TAP services and CDS X-Match answer in. As with FITS, only scalar numeric
/// columns are kept: text, booleans and arrays are left out.
pub fn read_bytes(bytes: &[u8]) -> Result<Document, ReadError> {
    let text = std::str::from_utf8(bytes).map_err(|e| ReadError::VoTable(e.to_string()))?;
    let xml = Xml::parse(text).map_err(|e| ReadError::VoTable(e.to_string()))?;

    let table = element(xml.root(), "TABLE").ok_or(ReadError::NoTable)?;
    let data = element(table, "DATA");
    if let Some(other) = data
        .and_then(|data| data.children().find(Node::is_element))
        .filter(|node| node.tag_name().name() != "TABLEDATA")
    {
        return Err(ReadError::Serialization(other.tag_name().name().to_owned()));
    }

    let fields: Vec<Node> = table
        .children()
        .filter(|node| node.tag_name().name() == "FIELD")
        .collect();
    let rows: Vec<Vec<&str>> = data
        .and_then(|data| element(data, "TABLEDATA"))
        .map(|tabledata| {
            tabledata
                .children()
                .filter(|node| node.tag_name().name() == "TR")
                .map(cells)
                .collect()
        })
        .unwrap_or_default();

    let columns = fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| column(*field, index, &rows))
        .collect::<Result<Vec<_>, _>>()?;

    let table =
        Table::new(rows.len(), unique(columns)).map_err(|e| ReadError::VoTable(e.to_string()))?;

    Ok(Document {
        table,
        truncated: overflowed(&xml),
    })
}

/// Whether the service cut the rows short at its limit, which it reports as an
/// `OVERFLOW` query status.
pub(crate) fn truncated(xml: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(xml) else {
        return false;
    };

    Xml::parse(text.trim_end_matches(['\0', ' '])).is_ok_and(|xml| overflowed(&xml))
}

fn overflowed(xml: &Xml) -> bool {
    xml.descendants().any(|node| {
        matches!(node.tag_name().name(), "INFO" | "PARAM")
            && node.attribute("name") == Some("QUERY_STATUS")
            && node
                .attribute("value")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("OVERFLOW"))
    })
}

fn element<'a, 'input>(parent: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    parent
        .descendants()
        .find(|node| node.tag_name().name() == name)
}

fn cells<'a>(row: Node<'a, '_>) -> Vec<&'a str> {
    row.children()
        .filter(|node| node.tag_name().name() == "TD")
        .map(|cell| cell.text().unwrap_or_default().trim())
        .collect()
}

enum Kind {
    Integer(Width),
    Real(Precision),
}

fn kind(field: Node) -> Option<Kind> {
    let scalar = field
        .attribute("arraysize")
        .is_none_or(|size| size.trim() == "1");
    if !scalar {
        return None;
    }

    match field.attribute("datatype")? {
        "unsignedByte" => Some(Kind::Integer(Width::U8)),
        "short" => Some(Kind::Integer(Width::I16)),
        "int" => Some(Kind::Integer(Width::I32)),
        "long" => Some(Kind::Integer(Width::I64)),
        "float" => Some(Kind::Real(Precision::Single)),
        "double" => Some(Kind::Real(Precision::Double)),
        _ => None,
    }
}

fn column<'a>(
    field: Node,
    index: usize,
    rows: &[Vec<&'a str>],
) -> Option<Result<Column, ReadError>> {
    let kind = kind(field)?;
    let name = field
        .attribute("name")
        .map_or_else(|| format!("col{}", index + 1), str::to_owned);
    let unit = field
        .attribute("unit")
        .map(str::trim)
        .filter(|unit| !unit.is_empty())
        .map(str::to_owned);
    let cell = |row: &Vec<&'a str>| -> &'a str { row.get(index).copied().unwrap_or_default() };

    let data = match kind {
        Kind::Real(precision) => Data::Real {
            values: rows.iter().map(|row| real(cell(row))).collect(),
            precision,
        },
        Kind::Integer(width) => {
            let declared = element(field, "VALUES")
                .and_then(|values| values.attribute("null"))
                .and_then(integer);
            let parsed: Result<Vec<Option<i64>>, _> = rows
                .iter()
                .map(|row| match cell(row) {
                    "" => Ok(None),
                    text => integer(text).map(Some).ok_or_else(|| {
                        ReadError::VoTable(format!("{name} holds {text}, which is not an integer"))
                    }),
                })
                .collect();
            let parsed = match parsed {
                Ok(parsed) => parsed,
                Err(error) => return Some(Err(error)),
            };
            let null = declared.or_else(|| parsed.contains(&None).then(|| lowest(width)));

            Data::Integer {
                values: parsed
                    .into_iter()
                    .map(|value| value.or(null).unwrap_or_default())
                    .collect(),
                null,
                width,
            }
        }
    };

    Some(Ok(Column { name, unit, data }))
}

fn real(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

fn integer(text: &str) -> Option<i64> {
    let text = text.trim();
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// A blank integer cell with no declared null needs a value no row holds. The
/// lowest value of the type is the one TABLEDATA writers least often use.
pub(crate) fn lowest(width: Width) -> i64 {
    match width {
        Width::U8 | Width::U16 | Width::U32 => i64::from(u8::MAX),
        Width::I8 => i8::MIN.into(),
        Width::I16 => i16::MIN.into(),
        Width::I32 => i32::MIN.into(),
        Width::I64 => i64::MIN,
    }
}

/// A crossmatch answer can name two columns alike, one from each side. The
/// later one gets a numbered name, since a table holds each name once.
pub(crate) fn unique(columns: Vec<Column>) -> Vec<Column> {
    let mut seen: Vec<String> = Vec::new();

    columns
        .into_iter()
        .map(|mut column| {
            let base = column.name.clone();
            let mut n = 1;
            while seen
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&column.name))
            {
                n += 1;
                column.name = format!("{base}_{n}");
            }
            seen.push(column.name.clone());
            column
        })
        .collect()
}
