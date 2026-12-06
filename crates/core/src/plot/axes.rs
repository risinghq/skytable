use rayon::prelude::*;

use super::scale::range;
use crate::table::{Column, Table};

const COLOUR_MAGNITUDE: (&str, &str) = ("bp_rp", "phot_g_mean_mag");

const SKY: [(&str, &str); 7] = [
    ("ra", "dec"),
    ("raj2000", "dej2000"),
    ("_raj2000", "_dej2000"),
    ("ra_icrs", "de_icrs"),
    ("ra_icrs", "dec_icrs"),
    ("glon", "glat"),
    ("l", "b"),
];

const LONGITUDES: [&str; 7] = ["ra", "raj2000", "_raj2000", "ra_icrs", "glon", "l", "elon"];

const FULL_TURN: f64 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axis {
    pub column: usize,
    pub inverted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axes {
    pub x: Axis,
    pub y: Axis,
}

impl Axes {
    pub fn columns(self) -> (usize, usize) {
        (self.x.column, self.y.column)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diagram {
    ColourMagnitude,
    Sky,
    Scatter,
}

pub fn diagram(x: &Column, y: &Column) -> Diagram {
    let is = |(x_name, y_name): (&str, &str)| {
        x.name.eq_ignore_ascii_case(x_name) && y.name.eq_ignore_ascii_case(y_name)
    };

    if is(COLOUR_MAGNITUDE) {
        Diagram::ColourMagnitude
    } else if SKY.into_iter().any(is) {
        Diagram::Sky
    } else {
        Diagram::Scatter
    }
}

pub fn period(column: &Column) -> Option<f64> {
    let named = LONGITUDES
        .iter()
        .any(|name| column.name.eq_ignore_ascii_case(name));
    let in_degrees = column
        .unit
        .as_deref()
        .is_none_or(|unit| unit.eq_ignore_ascii_case("deg"));

    (named && in_degrees).then_some(FULL_TURN)
}

pub fn sky(table: &Table) -> Option<(usize, usize)> {
    SKY.iter().find_map(|&(lon, lat)| pair(table, lon, lat))
}

pub fn defaults(table: &Table) -> Option<[Axes; 2]> {
    let sky = sky(table);
    let colour_magnitude = pair(table, COLOUR_MAGNITUDE.0, COLOUR_MAGNITUDE.1);

    let taken = |index: usize| sky.is_some_and(|(x, y)| index == x || index == y);
    let varying: Vec<usize> = (0..table.columns().len())
        .into_par_iter()
        .filter(|&index| varies(&table.columns()[index]))
        .collect();
    let mut plain: Vec<usize> = varying
        .iter()
        .copied()
        .filter(|&index| !taken(index) && !auxiliary(&table.columns()[index]))
        .collect();
    if plain.len() < 2 {
        plain = varying.clone();
    }

    let generic = |first: usize| -> Option<Axes> {
        let n = plain.len();
        if n < 2 {
            return None;
        }

        let x = plain[first % n];
        let y = plain[(first + 1) % n];
        Some(Axes {
            x: Axis {
                column: x,
                inverted: false,
            },
            y: Axis {
                column: y,
                inverted: is_magnitude(&table.columns()[y]),
            },
        })
    };

    let first = match colour_magnitude {
        Some((x, y)) => Axes {
            x: Axis {
                column: x,
                inverted: false,
            },
            y: Axis {
                column: y,
                inverted: true,
            },
        },
        None => generic(0)?,
    };

    let second = match sky {
        Some((x, y)) => Axes {
            x: Axis {
                column: x,
                inverted: true,
            },
            y: Axis {
                column: y,
                inverted: false,
            },
        },
        None if colour_magnitude.is_some() => generic(0)?,
        None => generic(2)?,
    };

    Some([first, second])
}

fn pair(table: &Table, x: &str, y: &str) -> Option<(usize, usize)> {
    Some((table.position(x)?, table.position(y)?))
}

fn varies(column: &Column) -> bool {
    range(&column.values()).is_some_and(|(low, high)| low < high)
}

fn auxiliary(column: &Column) -> bool {
    let name = column.name.to_ascii_lowercase();

    name.contains("error")
        || name.ends_with("_err")
        || name.starts_with("e_")
        || name == "id"
        || name.ends_with("_id")
        || name.ends_with("objid")
}

fn is_magnitude(column: &Column) -> bool {
    column
        .unit
        .as_deref()
        .is_some_and(|unit| unit.eq_ignore_ascii_case("mag"))
}
