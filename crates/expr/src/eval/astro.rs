use skytable_core::sky::{ARCSEC_PER_DEGREE, Point};

const KM_S_PER_AU_YR: f64 = 4.74047;
const RADIANS_PER_MAS: f64 = std::f64::consts::PI / (180.0 * ARCSEC_PER_DEGREE * 1000.0);

const ICRS_TO_GALACTIC: [Vector; 3] = [
    [
        -0.054_875_560_416_215_4,
        -0.873_437_090_234_885,
        -0.483_835_015_548_713_2,
    ],
    [
        0.494_109_427_875_583_7,
        -0.444_829_629_960_011_2,
        0.746_982_244_497_219,
    ],
    [
        -0.867_666_149_019_004_7,
        -0.198_076_373_431_201_5,
        0.455_983_776_175_066_9,
    ],
];

type Vector = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Astro {
    Separation,
    GalacticL,
    GalacticB,
    MotionL,
    MotionB,
    VelocityU,
    VelocityV,
    VelocityW,
    EpochRa,
    EpochDec,
}

impl Astro {
    pub(crate) fn at(self, args: &[f64]) -> f64 {
        let value = match self {
            Astro::Separation => separation(args),
            Astro::GalacticL => galactic(args).map(|(l, _)| l),
            Astro::GalacticB => galactic(args).map(|(_, b)| b),
            Astro::MotionL => galactic_motion(args).map(|(l, _)| l),
            Astro::MotionB => galactic_motion(args).map(|(_, b)| b),
            Astro::VelocityU => velocity(args).map(|uvw| uvw[0]),
            Astro::VelocityV => velocity(args).map(|uvw| uvw[1]),
            Astro::VelocityW => velocity(args).map(|uvw| uvw[2]),
            Astro::EpochRa => epoch(args).map(|(ra, _)| ra),
            Astro::EpochDec => epoch(args).map(|(_, dec)| dec),
        };
        value.unwrap_or(f64::NAN)
    }
}

fn separation(args: &[f64]) -> Option<f64> {
    let a = Point::from_degrees(args[0], args[1])?;
    let b = Point::from_degrees(args[2], args[3])?;

    Some(a.arcsec_to(b) / ARCSEC_PER_DEGREE)
}

fn galactic(args: &[f64]) -> Option<(f64, f64)> {
    let [_, _, r] = triad(args[0], args[1])?;

    Some(angles(rotate(r)))
}

fn galactic_motion(args: &[f64]) -> Option<(f64, f64)> {
    let [p, q, r] = triad(args[0], args[1])?;
    let motion = rotate(add(scale(p, args[2]), scale(q, args[3])));
    let (l, b) = angles(rotate(r));
    let [p, q, _] = triad(l, b)?;

    Some((dot(p, motion), dot(q, motion)))
}

fn velocity(args: &[f64]) -> Option<Vector> {
    let &[ra, dec, parallax, pmra, pmdec, rv] = args else {
        return None;
    };
    if parallax.is_nan() || parallax <= 0.0 {
        return None;
    }

    let [p, q, r] = triad(ra, dec)?;
    let tangential = scale(
        add(scale(p, pmra), scale(q, pmdec)),
        KM_S_PER_AU_YR / parallax,
    );

    Some(rotate(add(tangential, scale(r, rv))))
}

fn epoch(args: &[f64]) -> Option<(f64, f64)> {
    let &[ra, dec, parallax, pmra, pmdec, rv, years] = args else {
        return None;
    };

    let [p, q, r] = triad(ra, dec)?;
    let tangential = scale(add(scale(p, pmra), scale(q, pmdec)), RADIANS_PER_MAS);
    let radial = if parallax > 0.0 && rv.is_finite() {
        rv * parallax / KM_S_PER_AU_YR * RADIANS_PER_MAS
    } else {
        0.0
    };

    Some(angles(add(
        scale(r, 1.0 + radial * years),
        scale(tangential, years),
    )))
}

fn triad(lon: f64, lat: f64) -> Option<[Vector; 3]> {
    let r = Point::from_degrees(lon, lat)?;
    let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
    let (sin_lat, cos_lat) = lat.to_radians().sin_cos();

    Some([
        [-sin_lon, cos_lon, 0.0],
        [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        [r.x, r.y, r.z],
    ])
}

fn angles([x, y, z]: Vector) -> (f64, f64) {
    let lon = y.atan2(x).to_degrees().rem_euclid(360.0);
    let lat = z.atan2(x.hypot(y)).to_degrees();

    (if lon == 360.0 { 0.0 } else { lon }, lat)
}

fn rotate(v: Vector) -> Vector {
    ICRS_TO_GALACTIC.map(|row| dot(row, v))
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(v: Vector, by: f64) -> Vector {
    v.map(|c| c * by)
}
