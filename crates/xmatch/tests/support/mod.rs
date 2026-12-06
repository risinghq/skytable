#![allow(dead_code)]

use skytable_core::table::{Column, Data, Precision, Table};
use skytable_xmatch::{Cancel, Error, Matches, Mode, Side, crossmatch};

pub fn sky(positions: &[(f64, f64)]) -> Table {
    let real = |name: &str, values: Vec<f64>| Column {
        name: name.to_string(),
        unit: Some("deg".to_string()),
        data: Data::Real {
            values,
            precision: Precision::Double,
        },
    };

    Table::new(
        positions.len(),
        vec![
            real("ra", positions.iter().map(|p| p.0).collect()),
            real("dec", positions.iter().map(|p| p.1).collect()),
        ],
    )
    .unwrap()
}

pub fn run(a: &Table, b: &Table, radius: f64, mode: Mode) -> Result<Matches, Error> {
    crossmatch(&side(a), &side(b), radius, mode, &Cancel::new())
}

pub fn side(table: &Table) -> Side<'_> {
    Side {
        table,
        lon: "ra",
        lat: "dec",
    }
}

pub fn arcsec(value: f64) -> f64 {
    value / 3600.0
}
