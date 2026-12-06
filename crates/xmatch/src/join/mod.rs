mod gather;
mod null;

use std::collections::HashSet;

use rayon::prelude::*;
use skytable_core::table::{Column, Data, Precision, Table};

use crate::{Error, Matches, Pair};

use gather::gather;

#[derive(Clone, Copy, Debug)]
pub struct Join<'a> {
    pub prefix: &'a str,
    pub separation: &'a str,
    pub outer: bool,
}

pub fn join(a: &Table, b: &Table, matches: &Matches, options: &Join) -> Result<Table, Error> {
    let pairs = match matches {
        Matches::Pairs(pairs) => pairs,
        Matches::Unmatched(rows) => return subset(a, rows),
    };

    for pair in pairs {
        check(pair.a, a)?;
        check(pair.b, b)?;
    }

    let renamed = |column: &Column| format!("{}_{}", options.prefix, column.name);
    let names: Vec<String> = a
        .columns()
        .iter()
        .map(|column| column.name.clone())
        .chain(b.columns().iter().map(|column| renamed(column)))
        .chain([options.separation.to_string()])
        .collect();
    unique(&names)?;

    let rows = Rows::new(pairs, a.rows(), options.outer);

    let mut columns: Vec<Column> = a
        .columns()
        .par_iter()
        .map(|column| Column {
            name: column.name.clone(),
            unit: column.unit.clone(),
            data: gather(&column.data, &rows.a),
        })
        .chain(b.columns().par_iter().map(|column| Column {
            name: renamed(column),
            unit: column.unit.clone(),
            data: gather(&column.data, &rows.b),
        }))
        .collect();
    columns.push(Column {
        name: options.separation.to_string(),
        unit: Some("arcsec".to_string()),
        data: Data::Real {
            values: rows.separation,
            precision: Precision::Double,
        },
    });

    Ok(Table::new(rows.a.len(), columns)?)
}

fn subset(table: &Table, rows: &[usize]) -> Result<Table, Error> {
    for &row in rows {
        check(row, table)?;
    }

    let columns = table
        .columns()
        .par_iter()
        .map(|column| Column {
            name: column.name.clone(),
            unit: column.unit.clone(),
            data: gather(&column.data, rows),
        })
        .collect();

    Ok(Table::new(rows.len(), columns)?)
}

fn check(row: usize, table: &Table) -> Result<(), Error> {
    if row >= table.rows() {
        return Err(Error::Row {
            row,
            rows: table.rows(),
        });
    }

    Ok(())
}

fn unique(names: &[String]) -> Result<(), Error> {
    let mut seen = HashSet::new();

    for name in names {
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(Error::Duplicate(name.clone()));
        }
    }

    Ok(())
}

struct Rows {
    a: Vec<usize>,
    b: Vec<Option<usize>>,
    separation: Vec<f64>,
}

impl Rows {
    fn new(pairs: &[Pair], rows: usize, outer: bool) -> Rows {
        let mut sorted: Vec<&Pair> = pairs.iter().collect();
        sorted.sort_by_key(|pair| pair.a);

        let mut joined = Rows {
            a: Vec::with_capacity(pairs.len()),
            b: Vec::with_capacity(pairs.len()),
            separation: Vec::with_capacity(pairs.len()),
        };

        let mut next = sorted.into_iter().peekable();
        for row in 0..rows {
            let mut matched = false;

            while let Some(pair) = next.next_if(|pair| pair.a == row) {
                joined.push(row, Some(pair.b), pair.separation);
                matched = true;
            }

            if outer && !matched {
                joined.push(row, None, f64::NAN);
            }
        }

        joined
    }

    fn push(&mut self, a: usize, b: Option<usize>, separation: f64) {
        self.a.push(a);
        self.b.push(b);
        self.separation.push(separation);
    }
}
