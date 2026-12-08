use std::collections::HashSet;

use skytable_core::plot::View;

use crate::document::Series;

/// The length in pixels of an arrow of typical length.
const TYPICAL: f64 = 24.0;
/// Longer arrows are cut at this many typical lengths, so one fast row does not cross the plot.
const LONGEST: f64 = 3.0;
const HEAD: f64 = 6.0;
const HEAD_SHARE: f64 = 0.4;
const HEAD_ANGLE: f64 = 0.45;
/// The side in pixels of a cell that holds at most one arrow, since closer arrows hide each
/// other and a crowded field then reads as a blot.
const CELL: f64 = 16.0;

/// The arrows of a series as polylines in plot fractions, a shaft and a head for each row shown.
/// Both components share one pixel scale, so the arrow points the way the vector does whatever
/// the axis ranges; an inverted axis turns it too. `size` is the plot area in pixels.
pub fn segments(series: &Series, view: View, size: (f64, f64)) -> Vec<Vec<(f64, f64)>> {
    let Some(arrows) = &series.arrows else {
        return Vec::new();
    };

    let inside = |fraction: f64| (0.0..=1.0).contains(&fraction);
    let (width, height) = size;
    let cell = |(fx, fy): (f64, f64)| ((fx * width / CELL) as u32, (fy * height / CELL) as u32);
    let mut taken = HashSet::new();
    let shown = series
        .x
        .values
        .iter()
        .zip(&series.y.values)
        .map(|(&x, &y)| (view.x.fraction(x), view.y.fraction(y)))
        .enumerate()
        .filter(|&(row, (fx, fy))| {
            let vector = (arrows.across[row], arrows.up[row]);
            inside(fx) && inside(fy) && vector.0.is_finite() && vector.1.is_finite()
        })
        .filter(|&(_, tail)| taken.insert(cell(tail)));

    let turn = (
        (view.x.fraction(1.0) - view.x.fraction(0.0)).signum(),
        (view.y.fraction(1.0) - view.y.fraction(0.0)).signum(),
    );

    let mut lines = Vec::new();
    for (row, tail) in shown {
        let (across, up) = (arrows.across[row], arrows.up[row]);
        let length = across.hypot(up);
        if length == 0.0 {
            continue;
        }

        let pixels = TYPICAL * (length / arrows.typical).min(LONGEST);
        let direction = (turn.0 * across / length, turn.1 * up / length);
        let at = |from: (f64, f64), along: (f64, f64), by: f64| {
            (
                from.0 + along.0 * by / width,
                from.1 + along.1 * by / height,
            )
        };

        let tip = at(tail, direction, pixels);
        let head = HEAD.min(pixels * HEAD_SHARE);
        let barb = |angle: f64| {
            let (sin, cos) = angle.sin_cos();
            let back = (
                -(direction.0 * cos - direction.1 * sin),
                -(direction.0 * sin + direction.1 * cos),
            );
            at(tip, back, head)
        };

        lines.push(vec![tail, tip]);
        lines.push(vec![barb(HEAD_ANGLE), tip, barb(-HEAD_ANGLE)]);
    }

    lines
}

#[cfg(test)]
mod tests {
    use skytable_core::plot::{Scale, View};

    use super::segments;
    use crate::document::{Arrows, Series, Shape, Values};

    fn values(values: Vec<f64>) -> Values {
        Values {
            id: 0,
            revision: 0,
            column: 0,
            values,
            hidden: 0,
            label: String::new(),
            period: None,
            full: Scale::new(0.0, 1.0),
            central: Scale::new(0.0, 1.0),
        }
    }

    fn series(across: Vec<f64>, up: Vec<f64>) -> Series {
        let rows = across.len();

        Series {
            id: 0,
            shape: Shape::default(),
            x: values(vec![0.5; rows]),
            y: values(vec![0.5; rows]),
            arrows: Some(Arrows {
                across,
                up,
                typical: 1.0,
            }),
        }
    }

    fn upright() -> View {
        View {
            x: Scale::new(0.0, 1.0),
            y: Scale::new(1.0, 0.0),
        }
    }

    #[test]
    fn an_arrow_points_the_way_its_vector_does_on_screen() {
        let drawn = segments(&series(vec![0.0], vec![1.0]), upright(), (100.0, 100.0));
        let shaft = &drawn[0];

        assert_eq!(drawn.len(), 2);
        assert_eq!(shaft[0], (0.5, 0.5));
        assert!((shaft[1].0 - 0.5).abs() < 1e-9);
        assert!((shaft[1].1 - 0.26).abs() < 1e-9);
    }

    #[test]
    fn an_inverted_axis_turns_the_arrow() {
        let view = View {
            x: Scale::new(1.0, 0.0),
            ..upright()
        };
        let drawn = segments(&series(vec![1.0], vec![0.0]), view, (100.0, 100.0));

        assert!(drawn[0][1].0 < 0.5);
    }

    #[test]
    fn rows_that_share_a_spot_draw_one_arrow() {
        let drawn = segments(
            &series(vec![1.0; 50], vec![0.0; 50]),
            upright(),
            (100.0, 100.0),
        );

        assert_eq!(drawn.len(), 2);
    }

    #[test]
    fn a_long_arrow_is_cut_and_a_missing_one_is_skipped() {
        let drawn = segments(
            &series(vec![f64::NAN, 10.0], vec![1.0, 0.0]),
            upright(),
            (100.0, 100.0),
        );

        assert_eq!(drawn.len(), 2);
        assert!((drawn[0][1].0 - 0.5 - 0.72).abs() < 1e-9);
    }
}
