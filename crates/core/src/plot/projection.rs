use std::f64::consts::{FRAC_PI_2, PI};

const SPACING: f64 = 30.0;
const STEP: f64 = 3.0;
const ITERATIONS: usize = 40;
const CONVERGED: f64 = 1e-12;

/// How a sky plot maps longitude and latitude, in degrees, onto the plane.
///
/// Both all-sky projections fit the whole sphere into an ellipse that spans
/// -2 to 2 horizontally and -1 to 1 vertically. Longitude 0 sits at the centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Projection {
    #[default]
    Plane,
    Mollweide,
    Aitoff,
}

impl Projection {
    pub const ALL: [Projection; 3] = [Projection::Plane, Projection::Mollweide, Projection::Aitoff];

    pub fn is_plane(self) -> bool {
        self == Projection::Plane
    }

    /// The position of a point on the sphere. A point with a missing angle maps to NaN.
    pub fn project(self, longitude: f64, latitude: f64) -> (f64, f64) {
        if !longitude.is_finite() || !latitude.is_finite() {
            return (f64::NAN, f64::NAN);
        }

        match self {
            Projection::Plane => (longitude, latitude),
            Projection::Mollweide => mollweide(wrap(longitude), latitude),
            Projection::Aitoff => aitoff(wrap(longitude), latitude),
        }
    }

    /// Meridians and parallels every 30 degrees as polylines in the projected plane, with the
    /// outline of the sphere as the two edge meridians.
    pub fn graticule(self) -> Vec<Vec<(f64, f64)>> {
        if self.is_plane() {
            return Vec::new();
        }

        let steps = (180.0 / STEP) as usize;
        let meridian = |longitude: f64| -> Vec<(f64, f64)> {
            (0..=steps)
                .map(|i| self.project(longitude, -90.0 + STEP * i as f64))
                .collect()
        };
        let parallel = |latitude: f64| -> Vec<(f64, f64)> {
            (0..=2 * steps)
                .map(|i| self.project(-180.0 + STEP * i as f64, latitude))
                .collect()
        };

        let meridians = (-6..=6).map(|i| meridian(SPACING * f64::from(i)));
        let parallels = (-2..=2).map(|i| parallel(SPACING * f64::from(i)));

        meridians.chain(parallels).collect()
    }
}

fn wrap(longitude: f64) -> f64 {
    let wrapped = (longitude + 180.0).rem_euclid(360.0) - 180.0;

    if wrapped == -180.0 && longitude > 0.0 {
        180.0
    } else {
        wrapped
    }
}

fn mollweide(longitude: f64, latitude: f64) -> (f64, f64) {
    let lambda = longitude.to_radians();
    let phi = latitude.to_radians();
    let target = PI * phi.sin();

    let mut theta = phi;
    for _ in 0..ITERATIONS {
        let slope = 2.0 + 2.0 * (2.0 * theta).cos();
        if slope.abs() < CONVERGED {
            theta = FRAC_PI_2.copysign(phi);
            break;
        }

        let step = (2.0 * theta + (2.0 * theta).sin() - target) / slope;
        theta -= step;
        if step.abs() < CONVERGED {
            break;
        }
    }

    (2.0 / PI * lambda * theta.cos(), theta.sin())
}

fn aitoff(longitude: f64, latitude: f64) -> (f64, f64) {
    let lambda = longitude.to_radians();
    let phi = latitude.to_radians();

    let alpha = (phi.cos() * (lambda / 2.0).cos()).clamp(-1.0, 1.0).acos();
    let sinc = if alpha.abs() < CONVERGED {
        1.0
    } else {
        alpha.sin() / alpha
    };

    (
        2.0 / PI * 2.0 * phi.cos() * (lambda / 2.0).sin() / sinc,
        2.0 / PI * phi.sin() / sinc,
    )
}

#[cfg(test)]
mod tests {
    use super::Projection;

    const BOTH: [Projection; 2] = [Projection::Mollweide, Projection::Aitoff];

    fn near(found: (f64, f64), wanted: (f64, f64)) {
        assert!(
            (found.0 - wanted.0).abs() < 1e-9 && (found.1 - wanted.1).abs() < 1e-9,
            "{found:?} is not {wanted:?}"
        );
    }

    #[test]
    fn the_origin_is_the_centre_and_the_poles_are_the_top_and_bottom() {
        for projection in BOTH {
            near(projection.project(0.0, 0.0), (0.0, 0.0));
            near(projection.project(0.0, 90.0), (0.0, 1.0));
            near(projection.project(77.0, -90.0), (0.0, -1.0));
        }
    }

    #[test]
    fn the_equator_reaches_the_ends_of_the_ellipse() {
        for projection in BOTH {
            near(projection.project(180.0, 0.0), (2.0, 0.0));
            near(projection.project(-180.0, 0.0), (-2.0, 0.0));
        }
    }

    #[test]
    fn longitudes_a_turn_apart_land_on_the_same_point() {
        for projection in BOTH {
            near(
                projection.project(370.0, 20.0),
                projection.project(10.0, 20.0),
            );
        }
    }

    #[test]
    fn mollweide_solves_its_defining_equation() {
        let latitude = 45.0_f64;
        let (x, y) = Projection::Mollweide.project(90.0, latitude);

        let theta = y.asin();
        let lhs = 2.0 * theta + (2.0 * theta).sin();
        let rhs = std::f64::consts::PI * latitude.to_radians().sin();

        assert!((lhs - rhs).abs() < 1e-9, "{lhs} is not {rhs}");
        assert!((x - theta.cos()).abs() < 1e-9, "x was {x}");
    }

    #[test]
    fn aitoff_spaces_the_equator_evenly() {
        near(Projection::Aitoff.project(90.0, 0.0), (1.0, 0.0));
        near(Projection::Aitoff.project(-45.0, 0.0), (-0.5, 0.0));
    }

    #[test]
    fn every_point_of_the_sphere_stays_inside_the_ellipse() {
        for projection in BOTH {
            for longitude in (-180..=180).step_by(5) {
                for latitude in (-90..=90).step_by(5) {
                    let (x, y) = projection.project(f64::from(longitude), f64::from(latitude));

                    assert!(
                        (x / 2.0).powi(2) + y.powi(2) <= 1.0 + 1e-9,
                        "{longitude} {latitude} left the ellipse at {x} {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_missing_angle_projects_to_nothing() {
        let (x, y) = Projection::Aitoff.project(f64::NAN, 0.0);

        assert!(x.is_nan() && y.is_nan());
    }

    #[test]
    fn the_plane_has_no_graticule_and_the_sphere_does() {
        assert!(Projection::Plane.graticule().is_empty());
        assert_eq!(Projection::Mollweide.graticule().len(), 13 + 5);
    }
}
