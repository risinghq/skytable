mod support;

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use rand_distr::StandardNormal;
use skytable_xmatch::{Matches, Mode, Pair, separation};
use support::{run, sky};

const ROWS: usize = 2000;
const RADII: [f64; 3] = [0.15, 3.0, 40.0];

fn around(rng: &mut StdRng, centre: (f64, f64), sigma: f64) -> (f64, f64) {
    let (lon, lat) = (centre.0.to_radians(), centre.1.to_radians());
    let mut v = [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()];

    for axis in &mut v {
        *axis += sigma.to_radians() * rng.sample::<f64, _>(StandardNormal);
    }

    let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (
        v[1].atan2(v[0]).to_degrees().rem_euclid(360.0),
        (v[2] / norm).asin().to_degrees(),
    )
}

fn field(rng: &mut StdRng) -> Vec<(f64, f64)> {
    let centres = [(0.0, 0.0), (0.0, 90.0), (180.0, -89.99), (123.4, 45.6)];

    (0..ROWS)
        .map(|row| {
            if row % 97 == 0 {
                return (f64::NAN, 10.0);
            }

            around(rng, centres[row % centres.len()], 0.01)
        })
        .collect()
}

fn brute(a: &[(f64, f64)], b: &[(f64, f64)], radius: f64) -> Vec<Vec<Pair>> {
    a.iter()
        .enumerate()
        .map(|(row_a, &pa)| {
            b.iter()
                .enumerate()
                .filter_map(|(row_b, &pb)| {
                    let separation = separation(pa, pb)?;
                    (separation <= radius).then_some(Pair {
                        a: row_a,
                        b: row_b,
                        separation,
                    })
                })
                .collect()
        })
        .collect()
}

fn within(reference: &[Vec<Pair>], radius: f64) -> Vec<Vec<Pair>> {
    reference
        .iter()
        .map(|pairs| {
            let mut pairs: Vec<Pair> = pairs
                .iter()
                .filter(|pair| pair.separation <= radius)
                .copied()
                .collect();
            pairs.sort_by(|x, y| x.separation.total_cmp(&y.separation).then(x.b.cmp(&y.b)));
            pairs
        })
        .collect()
}

#[test]
fn the_index_agrees_with_a_brute_force_search() {
    let mut rng = StdRng::seed_from_u64(7);
    let a = field(&mut rng);
    let mut b: Vec<(f64, f64)> = a
        .iter()
        .map(|&p| {
            if p.0.is_nan() || rng.random_bool(0.2) {
                around(&mut rng, (0.0, 0.0), 0.01)
            } else {
                around(&mut rng, p, 2.0 / 3600.0)
            }
        })
        .collect();
    for &p in a.iter().step_by(5) {
        b.push(around(&mut rng, p, 0.05 / 3600.0));
        b.push(around(&mut rng, p, 0.05 / 3600.0));
    }

    let widest = brute(&a, &b, RADII[2]);

    for radius in RADII {
        let reference = within(&widest, radius);

        let best: Vec<Pair> = reference
            .iter()
            .filter_map(|p| p.first().copied())
            .collect();
        let all: Vec<Pair> = reference.iter().flatten().copied().collect();
        let unmatched: Vec<usize> = (0..a.len()).filter(|&r| reference[r].is_empty()).collect();

        assert!(!best.is_empty() && !unmatched.is_empty() && all.len() > best.len());
        assert_eq!(
            run(&sky(&a), &sky(&b), radius, Mode::Best).unwrap(),
            Matches::Pairs(best),
            "best within {radius}"
        );
        assert_eq!(
            run(&sky(&a), &sky(&b), radius, Mode::All).unwrap(),
            Matches::Pairs(all),
            "all within {radius}"
        );
        assert_eq!(
            run(&sky(&a), &sky(&b), radius, Mode::Unmatched).unwrap(),
            Matches::Unmatched(unmatched),
            "unmatched within {radius}"
        );
    }
}
