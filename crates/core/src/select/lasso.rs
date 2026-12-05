use rayon::prelude::*;

use super::Selection;

#[derive(Debug, Clone)]
pub struct Lasso {
    vertices: Vec<(f64, f64)>,
    low: (f64, f64),
    high: (f64, f64),
    band_height: f64,
    bands: Vec<Vec<usize>>,
}

impl Lasso {
    pub fn new(vertices: Vec<(f64, f64)>) -> Option<Self> {
        if vertices.len() < 3
            || vertices
                .iter()
                .any(|&(x, y)| !(x.is_finite() && y.is_finite()))
        {
            return None;
        }

        let low = vertices
            .iter()
            .fold((f64::INFINITY, f64::INFINITY), |(x, y), v| {
                (x.min(v.0), y.min(v.1))
            });
        let high = vertices
            .iter()
            .fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |(x, y), v| {
                (x.max(v.0), y.max(v.1))
            });

        if low.0 == high.0 || low.1 == high.1 {
            return None;
        }

        let count = vertices.len().clamp(16, 4096);
        let band_height = (high.1 - low.1) / count as f64;
        let mut bands = vec![Vec::new(); count];

        for edge in 0..vertices.len() {
            let (a, b) = (vertices[edge], vertices[(edge + 1) % vertices.len()]);
            let first = band(a.1.min(b.1), low.1, band_height, count);
            let last = band(a.1.max(b.1), low.1, band_height, count);

            for edges in &mut bands[first..=last] {
                edges.push(edge);
            }
        }

        Some(Self {
            vertices,
            low,
            high,
            band_height,
            bands,
        })
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        if !(x >= self.low.0 && x <= self.high.0 && y >= self.low.1 && y <= self.high.1) {
            return false;
        }

        let edges = &self.bands[band(y, self.low.1, self.band_height, self.bands.len())];
        let mut inside = false;

        for &edge in edges {
            let (a, b) = (
                self.vertices[edge],
                self.vertices[(edge + 1) % self.vertices.len()],
            );

            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }

        inside
    }

    pub fn select(&self, x: &[f64], y: &[f64]) -> Selection {
        Selection::from_mask(
            x.par_iter()
                .zip(y)
                .map(|(&xv, &yv)| self.contains(xv, yv))
                .collect(),
        )
    }
}

fn band(y: f64, low: f64, height: f64, count: usize) -> usize {
    (((y - low) / height) as usize).min(count - 1)
}

#[cfg(test)]
mod tests {
    use super::Lasso;

    fn crossings(vertices: &[(f64, f64)], x: f64, y: f64) -> bool {
        let mut inside = false;

        for i in 0..vertices.len() {
            let (a, b) = (vertices[i], vertices[(i + 1) % vertices.len()]);

            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }

        inside
    }

    #[test]
    fn selects_points_inside() {
        let square = vec![(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
        let notch = vec![
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 3.0),
            (2.0, 3.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 3.0),
            (0.0, 3.0),
        ];

        let cases = [
            ("square, inside", square.clone(), (1.0, 1.0), true),
            ("square, outside", square.clone(), (3.0, 1.0), false),
            (
                "square, missing value",
                square.clone(),
                (f64::NAN, 1.0),
                false,
            ),
            ("notch, left arm", notch.clone(), (0.5, 2.5), true),
            ("notch, inside the notch", notch.clone(), (1.5, 2.5), false),
            ("notch, base", notch.clone(), (1.5, 0.5), true),
            ("notch, right arm", notch.clone(), (2.5, 2.9), true),
        ];

        for (name, vertices, (x, y), want) in cases {
            let lasso = Lasso::new(vertices).expect("a valid lasso");

            assert_eq!(lasso.contains(x, y), want, "{name}");
        }
    }

    #[test]
    fn rejects_degenerate_shapes() {
        let cases = [
            ("two vertices", vec![(0.0, 0.0), (1.0, 1.0)]),
            ("flat", vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]),
            (
                "missing value",
                vec![(0.0, 0.0), (1.0, f64::NAN), (2.0, 1.0)],
            ),
        ];

        for (name, vertices) in cases {
            assert!(Lasso::new(vertices).is_none(), "{name}");
        }
    }

    #[test]
    fn matches_the_plain_crossing_test() {
        let vertices: Vec<(f64, f64)> = (0..200)
            .map(|i| {
                let angle = i as f64 / 200.0 * std::f64::consts::TAU;
                let radius = 1.0 + 0.4 * (7.0 * angle).sin();

                (radius * angle.cos(), radius * angle.sin())
            })
            .collect();
        let lasso = Lasso::new(vertices.clone()).expect("a valid lasso");

        let points: Vec<(f64, f64)> = (0..10_000)
            .map(|i| {
                let t = i as f64;
                (
                    (t * 0.618_034).fract() * 3.0 - 1.5,
                    (t * 0.414_214).fract() * 3.0 - 1.5,
                )
            })
            .collect();
        let (x, y): (Vec<f64>, Vec<f64>) = points.iter().copied().unzip();
        let selection = lasso.select(&x, &y);

        for (row, &(px, py)) in points.iter().enumerate() {
            assert_eq!(
                selection.mask()[row],
                crossings(&vertices, px, py),
                "point {row} at ({px}, {py})"
            );
        }
        assert!(selection.count() > 1000);
    }
}
