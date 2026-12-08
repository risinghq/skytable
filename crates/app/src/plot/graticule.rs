use skytable_core::plot::View;

const SLACK: f64 = 1e-6;

/// Guide lines, given in plot positions, as polylines in plot fractions with the top left corner
/// as the origin. Each polyline is cut where it leaves the view.
pub fn lines(guides: Vec<Vec<(f64, f64)>>, view: View) -> Vec<Vec<(f64, f64)>> {
    let inside = |fraction: f64| (-SLACK..=1.0 + SLACK).contains(&fraction);
    let mut runs = Vec::new();

    for line in guides {
        let mut run = Vec::new();

        for (x, y) in line {
            let at = (view.x.fraction(x), view.y.fraction(y));

            if at.0.is_finite() && at.1.is_finite() && inside(at.0) && inside(at.1) {
                run.push(at);
            } else if !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
        }

        if !run.is_empty() {
            runs.push(run);
        }
    }

    runs.retain(|run| run.len() > 1);
    runs
}

#[cfg(test)]
mod tests {
    use skytable_core::plot::{Projection, Scale, Turn, View};

    use super::lines;

    fn whole() -> View {
        View {
            x: Scale::new(2.0, -2.0),
            y: Scale::new(1.0, -1.0),
        }
    }

    #[test]
    fn the_plane_has_no_lines() {
        assert!(lines(Projection::Plane.graticule(), whole()).is_empty());
    }

    #[test]
    fn the_whole_sphere_fits_in_the_view() {
        let drawn = lines(Projection::Mollweide.graticule(), whole());

        assert_eq!(drawn.len(), 18);
        assert!(
            drawn
                .iter()
                .flatten()
                .all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
        );
    }

    #[test]
    fn a_zoomed_view_keeps_only_the_lines_in_it() {
        let view = View {
            x: Scale::new(0.5, -0.5),
            y: Scale::new(0.5, -0.5),
        };
        let drawn = lines(Projection::Aitoff.graticule(), view);

        assert!(!drawn.is_empty());
        assert!(drawn.len() < 18 + 20);
        assert!(
            drawn
                .iter()
                .flatten()
                .all(|&(x, y)| (-1e-6..=1.0 + 1e-6).contains(&x)
                    && (-1e-6..=1.0 + 1e-6).contains(&y))
        );
    }

    #[test]
    fn the_cube_of_a_turned_plot_shows_all_twelve_edges() {
        let view = View {
            x: Scale::new(-2.0, 2.0),
            y: Scale::new(2.0, -2.0),
        };

        assert_eq!(lines(Turn::default().cube(), view).len(), 12);
    }
}
