use skytable_core::sky::{ARCSEC_PER_DEGREE, Point};

pub fn separation(a: (f64, f64), b: (f64, f64)) -> Option<f64> {
    let a = Point::from_degrees(a.0, a.1)?;
    let b = Point::from_degrees(b.0, b.1)?;

    Some(a.arcsec_to(b))
}

pub(crate) fn chord(arcsec: f64) -> f64 {
    let angle = (arcsec / ARCSEC_PER_DEGREE)
        .to_radians()
        .min(std::f64::consts::PI);

    2.0 * (angle / 2.0).sin()
}
