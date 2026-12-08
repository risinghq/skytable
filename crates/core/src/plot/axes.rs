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

impl Axis {
    pub fn horizontal(table: &Table, column: usize) -> Axis {
        Axis {
            column,
            inverted: period(table, column).is_some(),
        }
    }

    pub fn vertical(table: &Table, column: usize) -> Axis {
        Axis {
            column,
            inverted: is_magnitude(&table.columns()[column]),
        }
    }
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
    } else if SKY.into_iter().any(is) || suffixed_pair(x, y) {
        Diagram::Sky
    } else {
        Diagram::Scatter
    }
}

pub fn period(table: &Table, column: usize) -> Option<f64> {
    let columns = table.columns();
    let longitude = &columns[column];
    let named = LONGITUDES
        .iter()
        .any(|name| longitude.name.eq_ignore_ascii_case(name));
    let in_degrees = longitude
        .unit
        .as_deref()
        .is_none_or(|unit| unit.eq_ignore_ascii_case("deg"));
    let paired = || {
        columns
            .iter()
            .any(|latitude| suffixed_pair(longitude, latitude))
    };

    ((named && in_degrees) || paired()).then_some(FULL_TURN)
}

pub fn sky(table: &Table) -> Option<(usize, usize)> {
    let columns = table.columns();
    let suffixed = || {
        (0..columns.len()).find_map(|x| {
            (0..columns.len())
                .find(|&y| suffixed_pair(&columns[x], &columns[y]))
                .map(|y| (x, y))
        })
    };

    SKY.iter()
        .find_map(|&(lon, lat)| pair(table, lon, lat))
        .or_else(suffixed)
}

/// Names outside the fixed list form a sky pair the way VizieR's `RAdeg` and
/// `DEdeg` or a calculated `ra_shift` and `dec_shift` do: `ra` and `dec` or
/// `de` with one shared suffix. Both must be in degrees, since a name alone
/// such as `radius` says nothing.
fn suffixed_pair(lon: &Column, lat: &Column) -> bool {
    let degrees = |column: &Column| {
        column
            .unit
            .as_deref()
            .is_some_and(|unit| unit.eq_ignore_ascii_case("deg"))
    };
    let lon_name = lon.name.to_ascii_lowercase();
    let lat_name = lat.name.to_ascii_lowercase();
    let Some(suffix) = lon_name.strip_prefix("ra") else {
        return false;
    };
    let shares = |prefix: &str| lat_name.strip_prefix(prefix) == Some(suffix);

    degrees(lon) && degrees(lat) && (shares("dec") || shares("de"))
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

        Some(axes(table, plain[first % n], plain[(first + 1) % n]))
    };

    let first = match colour_magnitude {
        Some((x, y)) => axes(table, x, y),
        None => generic(0)?,
    };

    let second = match sky {
        Some((x, y)) => axes(table, x, y),
        None if colour_magnitude.is_some() => generic(0)?,
        None => generic(2)?,
    };

    Some([first, second])
}

fn axes(table: &Table, x: usize, y: usize) -> Axes {
    Axes {
        x: Axis::horizontal(table, x),
        y: Axis::vertical(table, y),
    }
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
