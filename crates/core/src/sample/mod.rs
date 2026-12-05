mod write;

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use rand_distr::StandardNormal;

pub use write::{SampleColumn, Values, fits_plus};

const CENTRE: (f64, f64) = (56.75, 24.12);
const FIELD_RADIUS: f64 = 5.0;
const CLUSTER_RADIUS: f64 = 0.5;
const CLUSTER_DISTANCE: f64 = 136.0;
const CLUSTER_SHARE: f64 = 0.06;

const MAIN_SEQUENCE: [(f64, f64); 10] = [
    (-0.2, 0.2),
    (0.0, 1.2),
    (0.5, 3.6),
    (0.8, 4.8),
    (1.2, 6.4),
    (1.6, 8.2),
    (2.0, 9.6),
    (2.5, 11.0),
    (3.0, 12.4),
    (3.5, 13.8),
];

struct Star {
    ra: f64,
    dec: f64,
    g: f64,
    bp_rp: f64,
    parallax: f64,
    parallax_error: f64,
    teff: f64,
}

pub fn gaia(rows: usize, seed: u64) -> Vec<SampleColumn> {
    let mut rng = StdRng::seed_from_u64(seed);
    let stars: Vec<Star> = (0..rows).map(|_| star(&mut rng)).collect();

    let column = |name: &str, unit: &str, values: Values| SampleColumn {
        name: name.into(),
        unit: Some(unit.into()),
        values,
    };
    let floats = |f: fn(&Star) -> f64| Values::F32(stars.iter().map(|s| f(s) as f32).collect());
    let doubles = |f: fn(&Star) -> f64| Values::F64(stars.iter().map(f).collect());

    vec![
        column("ra", "deg", doubles(|s| s.ra)),
        column("ra_error", "mas", floats(|s| s.parallax_error * 0.7)),
        column("dec", "deg", doubles(|s| s.dec)),
        column("dec_error", "mas", floats(|s| s.parallax_error * 0.6)),
        column("phot_g_mean_mag", "mag", floats(|s| s.g)),
        column("bp_rp", "mag", floats(|s| s.bp_rp)),
        column("parallax", "mas", doubles(|s| s.parallax)),
        column("parallax_error", "mas", floats(|s| s.parallax_error)),
        column("teff_gspphot", "K", floats(|s| s.teff)),
    ]
}

pub fn gaia_fits(rows: usize, seed: u64) -> Vec<u8> {
    fits_plus(&gaia(rows, seed), &[("QUERY_STATUS", "OK")])
}

pub fn galaxies(rows: usize, seed: u64) -> Vec<SampleColumn> {
    let mut rng = StdRng::seed_from_u64(seed);

    let mut ids = Vec::with_capacity(rows);
    let mut redshift = Vec::with_capacity(rows);
    let mut magnitude = Vec::with_capacity(rows);
    let mut magnitude_error = Vec::with_capacity(rows);
    let mut radius = Vec::with_capacity(rows);
    let mut mass = Vec::with_capacity(rows);

    for row in 0..rows {
        let z = 0.01 + 1.4 * rng.random::<f64>().powf(1.6);
        let r = (16.0 + 5.5 * (1.0 + 8.0 * z).log10() + 0.9 * normal(&mut rng)).clamp(13.0, 25.0);

        ids.push(if rng.random_bool(0.002) {
            -1
        } else {
            1_000_000 + row as i64
        });
        redshift.push(z);
        magnitude.push(r as f32);
        magnitude_error.push((0.01 + 0.05 * 10f64.powf(0.3 * (r - 21.0))) as f32);
        radius.push((1.6 * (0.45 * normal(&mut rng)).exp() / (1.0 + 2.0 * z)) as f32);
        mass.push(if rng.random_bool(0.1) {
            f64::NAN
        } else {
            10.4 - 0.35 * (r - 19.0) + 1.1 * (1.0 + z).log10() + 0.25 * normal(&mut rng)
        });
    }

    let column = |name: &str, unit: Option<&str>, values: Values| SampleColumn {
        name: name.into(),
        unit: unit.map(Into::into),
        values,
    };

    vec![
        column(
            "obj_id",
            None,
            Values::I64 {
                values: ids,
                null: -1,
            },
        ),
        column("redshift", None, Values::F64(redshift)),
        column("mag_r", Some("mag"), Values::F32(magnitude)),
        column("mag_r_err", Some("mag"), Values::F32(magnitude_error)),
        column("half_light_radius", Some("arcsec"), Values::F32(radius)),
        column("log_stellar_mass", Some("dex"), Values::F64(mass)),
    ]
}

fn star(rng: &mut StdRng) -> Star {
    loop {
        let in_cluster = rng.random_bool(CLUSTER_SHARE);
        let (absolute, colour) = if in_cluster {
            main_sequence(rng, 0.08)
        } else {
            field_star(rng)
        };

        let distance = if in_cluster {
            CLUSTER_DISTANCE + 3.0 * normal(rng)
        } else {
            20.0 + 2980.0 * rng.random::<f64>().cbrt()
        };

        let extinction = if in_cluster {
            0.1
        } else {
            0.5 * distance / 1000.0 * rng.random::<f64>()
        };

        let g = absolute + 5.0 * (distance / 10.0).log10() + extinction;
        if !(3.0..21.0).contains(&g) {
            continue;
        }

        let (ra, dec) = if in_cluster {
            let u: f64 = rng.random_range(0.0..0.999);
            let radius = CLUSTER_RADIUS * (u / (1.0 - u)).sqrt();
            offset(radius.min(FIELD_RADIUS), rng.random_range(0.0..360.0))
        } else {
            let cos_max = FIELD_RADIUS.to_radians().cos();
            let cos_r: f64 = rng.random_range(cos_max..1.0);
            offset(cos_r.acos().to_degrees(), rng.random_range(0.0..360.0))
        };

        let parallax_error = 0.02 + 0.3 * 10f64.powf(0.2 * (g - 17.0));
        let two_parameter = g > 19.0 && rng.random_bool(0.4);
        let (parallax, parallax_error) = if two_parameter {
            (f64::NAN, f64::NAN)
        } else {
            (
                1000.0 / distance + parallax_error * normal(rng),
                parallax_error,
            )
        };

        let bp_rp = if rng.random_bool(if g > 20.0 { 0.2 } else { 0.02 }) {
            f64::NAN
        } else {
            colour + extinction / 2.0 + 0.02 * (g - 12.0).max(1.0) * normal(rng)
        };

        let teff = if g > 19.0 || bp_rp.is_nan() || rng.random_bool(0.5) {
            f64::NAN
        } else {
            ((3300.0 + 5800.0 * (-1.2 * bp_rp).exp()) * (1.0 + 0.03 * normal(rng))).max(2500.0)
        };

        return Star {
            ra,
            dec,
            g,
            bp_rp,
            parallax,
            parallax_error,
            teff,
        };
    }
}

fn field_star(rng: &mut StdRng) -> (f64, f64) {
    let kind: f64 = rng.random();

    if kind < 0.80 {
        main_sequence(rng, 0.3)
    } else if kind < 0.89 {
        let colour = rng.random_range(0.9..1.8);
        (3.5 - 4.5 * (colour - 0.9) / 0.9 + 0.2 * normal(rng), colour)
    } else if kind < 0.95 {
        (0.45 + 0.15 * normal(rng), 1.15 + 0.05 * normal(rng))
    } else {
        let colour = rng.random_range(-0.3..0.6);
        (
            11.5 + 3.5 * (colour + 0.3) / 0.9 + 0.3 * normal(rng),
            colour,
        )
    }
}

fn main_sequence(rng: &mut StdRng, spread: f64) -> (f64, f64) {
    let colour = -0.1 + 3.4 * rng.random::<f64>().powf(1.6);
    let binary = if rng.random_bool(0.2) { -0.75 } else { 0.0 };

    (
        interpolate(&MAIN_SEQUENCE, colour) + binary + spread * normal(rng),
        colour,
    )
}

fn interpolate(points: &[(f64, f64)], x: f64) -> f64 {
    let i = points
        .windows(2)
        .position(|w| x <= w[1].0)
        .unwrap_or(points.len() - 2);
    let (a, b) = (points[i], points[i + 1]);

    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

fn offset(radius: f64, angle: f64) -> (f64, f64) {
    let (ra0, dec0) = (CENTRE.0.to_radians(), CENTRE.1.to_radians());
    let (r, a) = (radius.to_radians(), angle.to_radians());

    let dec = (dec0.sin() * r.cos() + dec0.cos() * r.sin() * a.cos()).asin();
    let ra = ra0 + (a.sin() * r.sin()).atan2(dec0.cos() * r.cos() - dec0.sin() * r.sin() * a.cos());

    (ra.to_degrees().rem_euclid(360.0), dec.to_degrees())
}

fn normal(rng: &mut StdRng) -> f64 {
    rng.sample(StandardNormal)
}
