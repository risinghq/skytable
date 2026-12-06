use rayon::prelude::*;

use super::{Column, Data};
use crate::select::Selection;

const SIGN_BIT: u64 = 1 << 63;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

pub fn sort(column: &Column, direction: Direction) -> Vec<u32> {
    let mut keys: Vec<(bool, u64, u32)> = match &column.data {
        Data::Real { values, .. } => keyed(values, |&v| v.is_finite().then(|| real_key(v))),
        Data::Integer { values, null, .. } => keyed(values, |&v| {
            (Some(v) != *null).then_some(v as u64 ^ SIGN_BIT)
        }),
        Data::Unsigned { values, null } => keyed(values, |&v| (Some(v) != *null).then_some(v)),
    };

    if direction == Direction::Descending {
        keys.par_iter_mut()
            .filter(|(missing, ..)| !missing)
            .for_each(|(_, key, _)| *key = !*key);
    }

    keys.par_sort_unstable();
    keys.into_par_iter().map(|(_, _, row)| row).collect()
}

fn keyed<T: Sync>(values: &[T], key: impl Fn(&T) -> Option<u64> + Sync) -> Vec<(bool, u64, u32)> {
    values
        .par_iter()
        .enumerate()
        .map(|(row, value)| match key(value) {
            Some(key) => (false, key, row as u32),
            None => (true, 0, row as u32),
        })
        .collect()
}

fn real_key(value: f64) -> u64 {
    let bits = value.to_bits();

    if bits & SIGN_BIT == 0 {
        bits | SIGN_BIT
    } else {
        !bits
    }
}

pub fn visible(rows: usize, order: Option<&[u32]>, only: Option<&Selection>) -> Vec<u32> {
    let all: Vec<u32>;
    let order = match order {
        Some(order) => order,
        None => {
            all = (0..rows as u32).collect();
            &all
        }
    };

    match only {
        Some(selection) => order
            .par_iter()
            .copied()
            .filter(|&row| selection.contains(row as usize))
            .collect(),
        None => order.to_vec(),
    }
}
