use std::ops::RangeInclusive;

use rayon::prelude::*;

use super::{Point, chord};
use crate::{Cancel, Error};

const BITS: u32 = 21;
const LAST: u64 = (1 << BITS) - 1;
const SLACK: f64 = 1e-9;

pub(crate) struct Grid {
    radius: f64,
    edge: f64,
    keys: Vec<u64>,
    rows: Vec<usize>,
    points: Vec<Point>,
}

impl Grid {
    // A cube cell is at least as wide as the chord of the radius, so every
    // point within the radius lies in the 3 × 3 × 3 cells around the query's
    // cell. The slack covers rounding in the unit vectors; the floor keeps
    // every cell index within BITS bits.
    pub(crate) fn new(
        points: &[Option<Point>],
        radius: f64,
        cancel: &Cancel,
    ) -> Result<Grid, Error> {
        let edge = (chord(radius) + SLACK).max(2.0 / LAST as f64);

        let mut cells: Vec<(u64, usize, Point)> = points
            .par_iter()
            .enumerate()
            .filter_map(|(row, point)| point.map(|point| (key(cell(point, edge)), row, point)))
            .collect();
        cancel.check()?;

        cells.par_sort_unstable_by_key(|&(key, row, _)| (key, row));
        cancel.check()?;

        Ok(Grid {
            radius,
            edge,
            keys: cells.par_iter().map(|cell| cell.0).collect(),
            rows: cells.par_iter().map(|cell| cell.1).collect(),
            points: cells.par_iter().map(|cell| cell.2).collect(),
        })
    }

    pub(crate) fn near(&self, point: Point) -> impl Iterator<Item = (usize, f64)> + '_ {
        let [i, j, k] = cell(point, self.edge);
        let ks = neighbours(k);

        neighbours(i)
            .flat_map(move |i| neighbours(j).map(move |j| (i, j)))
            .flat_map(move |(i, j)| {
                let low = key([i, j, *ks.start()]);
                let high = key([i, j, *ks.end()]);
                let start = self.keys.partition_point(|&key| key < low);
                let end = self.keys.partition_point(|&key| key <= high);

                start..end
            })
            .filter_map(move |index| {
                let separation = point.arcsec_to(self.points[index]);

                (separation <= self.radius).then_some((self.rows[index], separation))
            })
    }
}

fn cell(point: Point, edge: f64) -> [u64; 3] {
    [point.x, point.y, point.z].map(|v| (((v + 1.0) / edge) as u64).min(LAST))
}

fn key([i, j, k]: [u64; 3]) -> u64 {
    (i << (2 * BITS)) | (j << BITS) | k
}

fn neighbours(index: u64) -> RangeInclusive<u64> {
    index.saturating_sub(1)..=(index + 1).min(LAST)
}
