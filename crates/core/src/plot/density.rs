use rayon::prelude::*;

use super::View;
use crate::select::Selection;

const OUTSIDE: u32 = u32::MAX;

#[derive(Debug, Clone, PartialEq)]
pub struct Density {
    pub width: usize,
    pub height: usize,
    cells: Vec<u32>,
    all: Vec<u32>,
    source: Option<Vec<u32>>,
}

impl Density {
    pub fn new(x: &[f64], y: &[f64], view: View, width: usize, height: usize) -> Self {
        let kx = width as f64 / (view.x.end - view.x.start);
        let ky = height as f64 / (view.y.end - view.y.start);
        let (w, h) = (width as f64, height as f64);

        let cells: Vec<u32> = x
            .par_iter()
            .zip(y)
            .map(|(&xv, &yv)| {
                let fx = (xv - view.x.start) * kx;
                let fy = (yv - view.y.start) * ky;

                if fx >= 0.0 && fx < w && fy >= 0.0 && fy < h {
                    (fy as usize * width + fx as usize) as u32
                } else {
                    OUTSIDE
                }
            })
            .collect();

        let mut all = vec![0; width * height];
        for &cell in &cells {
            if cell != OUTSIDE {
                all[cell as usize] += 1;
            }
        }

        Self {
            width,
            height,
            cells,
            all,
            source: None,
        }
    }

    pub fn with_dots(mut self, radius: usize) -> Self {
        if radius == 0 {
            return self;
        }

        let source = spread(&self.all, self.width, self.height, radius);
        self.all = pick(&source, &self.all);
        self.source = Some(source);
        self
    }

    pub fn all(&self) -> &[u32] {
        &self.all
    }

    pub fn selected(&self, selection: &Selection) -> Vec<u32> {
        let mut selected = vec![0; self.all.len()];

        for (&cell, &chosen) in self.cells.iter().zip(selection.mask()) {
            if chosen && cell != OUTSIDE {
                selected[cell as usize] += 1;
            }
        }

        match &self.source {
            Some(source) => pick(source, &selected),
            None => selected,
        }
    }
}

fn pick(source: &[u32], counts: &[u32]) -> Vec<u32> {
    source
        .par_iter()
        .map(|&cell| match cell {
            OUTSIDE => 0,
            cell => counts[cell as usize],
        })
        .collect()
}

fn spread(counts: &[u32], width: usize, height: usize, radius: usize) -> Vec<u32> {
    let denser = |a: u32, b: u32| match (a, b) {
        (OUTSIDE, b) => b,
        (a, OUTSIDE) => a,
        (a, b) if counts[b as usize] > counts[a as usize] => b,
        (a, _) => a,
    };
    let window = |at: usize, limit: usize| at.saturating_sub(radius)..(at + radius + 1).min(limit);

    let mut across = vec![OUTSIDE; counts.len()];
    across
        .par_chunks_mut(width.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                *out = window(x, width)
                    .map(|near| y * width + near)
                    .filter(|&cell| counts[cell] > 0)
                    .fold(OUTSIDE, |best, cell| denser(best, cell as u32));
            }
        });

    let mut source = vec![OUTSIDE; counts.len()];
    source
        .par_chunks_mut(width.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                let cell = y * width + x;

                *out = if counts[cell] > 0 {
                    cell as u32
                } else {
                    window(y, height)
                        .map(|near| across[near * width + x])
                        .fold(OUTSIDE, denser)
                };
            }
        });

    source
}

#[cfg(test)]
mod tests {
    use super::Density;
    use crate::plot::{Scale, View};
    use crate::select::Selection;

    #[test]
    fn places_points_by_view() {
        let x = [0.1, 0.9, 0.9, f64::NAN, 2.0];
        let y = [0.1, 0.1, 0.9, 0.5, 0.5];
        let selection = Selection::from_mask(vec![false, true, false, false, false]);

        let cases = [
            (
                "ascending",
                View {
                    x: Scale::new(0.0, 1.0),
                    y: Scale::new(0.0, 1.0),
                },
                [1, 1, 0, 1],
                [0, 1, 0, 0],
            ),
            (
                "x descending, y descending",
                View {
                    x: Scale::new(1.0, 0.0),
                    y: Scale::new(1.0, 0.0),
                },
                [1, 0, 1, 1],
                [0, 0, 1, 0],
            ),
        ];

        for (name, view, all, selected) in cases {
            let density = Density::new(&x, &y, view, 2, 2);

            assert_eq!(density.all(), all, "{name}: all");
            assert_eq!(density.selected(&selection), selected, "{name}: selected");
            assert_eq!(
                density.selected(&Selection::default()),
                [0; 4],
                "{name}: no selection"
            );
        }
    }

    #[test]
    fn widens_points_into_dots() {
        let mut x = vec![0.5];
        let mut y = vec![0.5];
        x.extend([2.5; 1000]);
        y.extend([2.5; 1000]);
        let selection = Selection::from_rows(x.len(), [0]);
        let view = View {
            x: Scale::new(0.0, 5.0),
            y: Scale::new(0.0, 5.0),
        };

        let density = Density::new(&x, &y, view, 5, 5).with_dots(1);

        #[rustfmt::skip]
        let all = [
            1, 1, 0, 0, 0,
            1, 1000, 1000, 1000, 0,
            0, 1000, 1000, 1000, 0,
            0, 1000, 1000, 1000, 0,
            0, 0, 0, 0, 0,
        ];
        #[rustfmt::skip]
        let selected = [
            1, 1, 0, 0, 0,
            1, 0, 0, 0, 0,
            0, 0, 0, 0, 0,
            0, 0, 0, 0, 0,
            0, 0, 0, 0, 0,
        ];

        assert_eq!(
            density.all(),
            all,
            "each point fills its neighbours, the denser one wins"
        );
        assert_eq!(
            density.selected(&selection),
            selected,
            "a widened cell keeps the selection of its source"
        );
    }
}
