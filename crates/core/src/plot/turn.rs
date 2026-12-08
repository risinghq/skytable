/// The orientation of a 3-D plot, in whole degrees.
///
/// The three columns are first scaled into the cube from -1 to 1. Yaw turns the cube about the
/// vertical axis and pitch then tilts it towards the viewer. The plot shows the cube from the front
/// without perspective, so the turned x and y are the position on the plane and depth drops out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub yaw: i32,
    pub pitch: i32,
}

const LIMIT: i32 = 90;

const CORNERS: [[f64; 3]; 8] = [
    [-1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [1.0, 1.0, 1.0],
    [-1.0, 1.0, 1.0],
];

const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 4),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

impl Default for Turn {
    /// An oblique view, so the depth axis shows from the first frame.
    fn default() -> Self {
        Self { yaw: 30, pitch: 20 }
    }
}

impl Turn {
    /// The size of one step of the rotate buttons, in degrees.
    pub const STEP: i32 = 15;

    /// The turn after `yaw` and `pitch` more degrees. Yaw wraps around a full turn. Pitch stops at
    /// straight above and straight below, since tilting past them would flip the picture.
    pub fn by(self, yaw: i32, pitch: i32) -> Self {
        Self {
            yaw: (self.yaw + yaw).rem_euclid(360),
            pitch: (self.pitch + pitch).clamp(-LIMIT, LIMIT),
        }
    }

    /// The position on the plane of a point of the cube. A point with a missing coordinate maps to
    /// NaN.
    pub fn place(self, [x, y, z]: [f64; 3]) -> (f64, f64) {
        let (yaw_sin, yaw_cos) = f64::from(self.yaw).to_radians().sin_cos();
        let (pitch_sin, pitch_cos) = f64::from(self.pitch).to_radians().sin_cos();

        let across = x * yaw_cos + z * yaw_sin;
        let deep = z * yaw_cos - x * yaw_sin;
        let up = y * pitch_cos - deep * pitch_sin;

        (across, up)
    }

    /// The twelve edges of the cube as segments on the plane.
    pub fn cube(self) -> Vec<Vec<(f64, f64)>> {
        EDGES
            .iter()
            .map(|&(from, to)| vec![self.place(CORNERS[from]), self.place(CORNERS[to])])
            .collect()
    }
}

/// The values scaled linearly so the smallest finite one is -1 and the largest is 1. A column with
/// one distinct value sits at 0, and missing values stay NaN.
pub fn unit(values: &[f64]) -> Vec<f64> {
    let (low, high) = values
        .iter()
        .filter(|value| value.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &value| {
            (low.min(value), high.max(value))
        });
    let span = high - low;

    values
        .iter()
        .map(|&value| {
            if !value.is_finite() {
                f64::NAN
            } else if span > 0.0 {
                2.0 * (value - low) / span - 1.0
            } else {
                0.0
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Turn, unit};

    fn near(found: (f64, f64), wanted: (f64, f64)) {
        assert!(
            (found.0 - wanted.0).abs() < 1e-9 && (found.1 - wanted.1).abs() < 1e-9,
            "{found:?} is not {wanted:?}"
        );
    }

    #[test]
    fn facing_the_cube_shows_x_and_y_as_they_are() {
        let front = Turn { yaw: 0, pitch: 0 };

        near(front.place([0.3, -0.7, 0.9]), (0.3, -0.7));
    }

    #[test]
    fn a_quarter_turn_puts_depth_across() {
        let side = Turn { yaw: 90, pitch: 0 };

        near(side.place([0.5, 0.2, 0.8]), (0.8, 0.2));
    }

    #[test]
    fn looking_from_above_puts_depth_up() {
        let above = Turn { yaw: 0, pitch: 90 };

        near(above.place([0.5, 0.2, -0.8]), (0.5, 0.8));
    }

    #[test]
    fn yaw_wraps_and_pitch_stops_at_the_poles() {
        let turned = Turn {
            yaw: 350,
            pitch: 80,
        }
        .by(15, 15);

        assert_eq!(turned, Turn { yaw: 5, pitch: 90 });
        assert_eq!(
            turned.by(-15, -200),
            Turn {
                yaw: 350,
                pitch: -90
            }
        );
    }

    #[test]
    fn the_cube_has_twelve_edges_that_stay_near_the_centre() {
        let edges = Turn::default().cube();

        assert_eq!(edges.len(), 12);
        assert!(
            edges
                .iter()
                .flatten()
                .all(|(x, y)| x.hypot(*y) <= 3.0_f64.sqrt() + 1e-9)
        );
    }

    #[test]
    fn unit_spans_the_cube_and_keeps_missing_values() {
        let scaled = unit(&[10.0, f64::NAN, 30.0, 20.0]);

        assert_eq!(scaled[0], -1.0);
        assert!(scaled[1].is_nan());
        assert_eq!(scaled[2], 1.0);
        assert_eq!(scaled[3], 0.0);
        assert_eq!(unit(&[4.0, 4.0]), vec![0.0, 0.0]);
    }
}
