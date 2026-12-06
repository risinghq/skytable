use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use rand_distr::StandardNormal;
use skytable_core::table::{Column, Data, Precision, Table, Width};
use skytable_xmatch::{Cancel, Join, Matches, Mode, Side, crossmatch, join};

const RADIUS: f64 = 1.0;
const REPEATS: usize = 3;

#[derive(Clone, Copy)]
enum Layout {
    Field,
    Sky,
}

fn main() {
    println!(
        "Radius {RADIUS}″, {} threads, median of {REPEATS} runs.\n",
        rayon::current_num_threads()
    );
    println!(
        "| rows per side | layout | best ms | all ms | unmatched ms | outer join ms | best pairs | all pairs | unmatched |"
    );
    println!("|---:|---|---:|---:|---:|---:|---:|---:|---:|");

    for rows in [100_000, 1_000_000] {
        for layout in [Layout::Field, Layout::Sky] {
            bench(rows, layout);
        }
    }
}

fn bench(rows: usize, layout: Layout) {
    let mut rng = StdRng::seed_from_u64(rows as u64);
    let a: Vec<(f64, f64)> = (0..rows).map(|_| position(&mut rng, layout)).collect();
    let b: Vec<(f64, f64)> = a
        .iter()
        .map(|&p| {
            if rng.random_bool(0.2) {
                position(&mut rng, layout)
            } else {
                nudge(&mut rng, p)
            }
        })
        .collect();

    let (a, b) = (table(&a), table(&b));
    let side = |table| Side {
        table,
        lon: "ra",
        lat: "dec",
    };
    let run = |mode| crossmatch(&side(&a), &side(&b), RADIUS, mode, &Cancel::new()).unwrap();

    let best = run(Mode::Best);
    let all = run(Mode::All);
    let unmatched = run(Mode::Unmatched);

    let options = Join {
        prefix: "b",
        separation: "separation",
        outer: true,
    };

    println!(
        "| {rows} | {} | {} | {} | {} | {} | {} | {} | {} |",
        match layout {
            Layout::Field => "10° field across RA 0",
            Layout::Sky => "whole sky",
        },
        millis(median(|| drop(run(Mode::Best)))),
        millis(median(|| drop(run(Mode::All)))),
        millis(median(|| drop(run(Mode::Unmatched)))),
        millis(median(|| drop(join(&a, &b, &best, &options).unwrap()))),
        count(&best),
        count(&all),
        count(&unmatched),
    );
}

fn position(rng: &mut StdRng, layout: Layout) -> (f64, f64) {
    match layout {
        Layout::Field => {
            let dec: f64 = 30.0 + rng.random_range(-5.0..5.0);
            let ra: f64 = rng.random_range(-5.0..5.0) / dec.to_radians().cos();
            (ra.rem_euclid(360.0), dec)
        }
        Layout::Sky => (
            rng.random_range(0.0..360.0),
            rng.random_range(-1.0f64..1.0).asin().to_degrees(),
        ),
    }
}

fn nudge(rng: &mut StdRng, (ra, dec): (f64, f64)) -> (f64, f64) {
    let sigma = 0.3 / 3600.0;
    let dec = (dec + sigma * rng.sample::<f64, _>(StandardNormal)).clamp(-90.0, 90.0);
    let ra = ra + sigma * rng.sample::<f64, _>(StandardNormal) / dec.to_radians().cos().max(1e-6);

    (ra.rem_euclid(360.0), dec)
}

fn table(positions: &[(f64, f64)]) -> Table {
    let real = |name: &str, values: Vec<f64>| Column {
        name: name.to_string(),
        unit: Some("deg".to_string()),
        data: Data::Real {
            values,
            precision: Precision::Double,
        },
    };
    let id = Column {
        name: "id".to_string(),
        unit: None,
        data: Data::Integer {
            values: (0..positions.len() as i64).collect(),
            null: None,
            width: Width::I64,
        },
    };

    Table::new(
        positions.len(),
        vec![
            real("ra", positions.iter().map(|p| p.0).collect()),
            real("dec", positions.iter().map(|p| p.1).collect()),
            id,
        ],
    )
    .unwrap()
}

fn count(matches: &Matches) -> usize {
    match matches {
        Matches::Pairs(pairs) => pairs.len(),
        Matches::Unmatched(rows) => rows.len(),
    }
}

fn median(mut f: impl FnMut()) -> Duration {
    let mut times: Vec<Duration> = (0..REPEATS)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[REPEATS / 2]
}

fn millis(duration: Duration) -> String {
    format!("{:.0}", duration.as_secs_f64() * 1000.0)
}
