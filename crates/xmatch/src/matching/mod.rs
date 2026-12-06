mod side;

use rayon::prelude::*;

use crate::sky::{Grid, Point};
use crate::{Cancel, Error};

pub use side::Side;

const CHUNK: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Best,
    All,
    Unmatched,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    pub separation: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Matches {
    Pairs(Vec<Pair>),
    Unmatched(Vec<usize>),
}

pub fn crossmatch(
    a: &Side,
    b: &Side,
    radius: f64,
    mode: Mode,
    cancel: &Cancel,
) -> Result<Matches, Error> {
    if !(radius.is_finite() && radius > 0.0) {
        return Err(Error::Radius(radius));
    }

    let a = a.points()?;
    let b = b.points()?;
    cancel.check()?;

    let grid = Grid::new(&b, radius, cancel)?;

    Ok(match mode {
        Mode::Best => Matches::Pairs(each_row(&a, cancel, |row, point, out| {
            let nearest = point.and_then(|point| {
                grid.near(point)
                    .min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0)))
            });

            if let Some((b, separation)) = nearest {
                out.push(Pair {
                    a: row,
                    b,
                    separation,
                });
            }
        })?),

        Mode::All => Matches::Pairs(each_row(&a, cancel, |row, point, out| {
            let Some(point) = point else { return };
            let start = out.len();

            out.extend(grid.near(point).map(|(b, separation)| Pair {
                a: row,
                b,
                separation,
            }));
            out[start..]
                .sort_unstable_by(|x, y| x.separation.total_cmp(&y.separation).then(x.b.cmp(&y.b)));
        })?),

        Mode::Unmatched => Matches::Unmatched(each_row(&a, cancel, |row, point, out| {
            if point.is_none_or(|point| grid.near(point).next().is_none()) {
                out.push(row);
            }
        })?),
    })
}

fn each_row<T: Send>(
    points: &[Option<Point>],
    cancel: &Cancel,
    visit: impl Fn(usize, Option<Point>, &mut Vec<T>) + Sync,
) -> Result<Vec<T>, Error> {
    let chunks: Vec<Vec<T>> = points
        .par_chunks(CHUNK)
        .enumerate()
        .map(|(index, chunk)| {
            cancel.check()?;

            let mut out = Vec::new();
            for (offset, &point) in chunk.iter().enumerate() {
                visit(index * CHUNK + offset, point, &mut out);
            }

            Ok(out)
        })
        .collect::<Result<_, Error>>()?;

    Ok(chunks.into_iter().flatten().collect())
}
