use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use skytable_expr::{Column, Columns, Condition, Number};

const ROWS: usize = 1_000_000;
const REPEATS: usize = 15;
const ABSOLUTE_MAGNITUDE: &str = "phot_g_mean_mag + 5 * log10(parallax) - 10";
const GOOD_PARALLAX: &str = "parallax > 0 && parallax_over_error > 10";

struct Sample {
    mag: Vec<f64>,
    parallax: Vec<f64>,
    over_error: Vec<f64>,
}

fn main() {
    let sample = sample(ROWS);
    let mut columns = Columns::new(ROWS);
    columns
        .insert("phot_g_mean_mag", Column::Real(&sample.mag))
        .expect("a column");
    columns
        .insert("parallax", Column::Real(&sample.parallax))
        .expect("a column");
    columns
        .insert("parallax_over_error", Column::Real(&sample.over_error))
        .expect("a column");

    let threads = rayon::current_num_threads();
    let single = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .expect("a thread pool");

    println!("| expression | rows | result | ms, {threads} threads | ms, 1 thread |");
    println!("|---|---:|---:|---:|---:|");

    let number = || {
        Number::parse(ABSOLUTE_MAGNITUDE, &columns)
            .expect("a number")
            .evaluate()
    };
    let present = number().iter().filter(|v| !v.is_nan()).count();
    println!(
        "| `{ABSOLUTE_MAGNITUDE}` | {ROWS} | {present} present | {:.2} | {:.2} |",
        ms(median(number)),
        ms(single.install(|| median(number))),
    );

    let condition = || {
        Condition::parse(GOOD_PARALLAX, &columns)
            .expect("a condition")
            .evaluate()
    };
    let kept = condition().iter().filter(|&&m| m).count();
    println!(
        "| `{GOOD_PARALLAX}` | {ROWS} | {kept} kept | {:.2} | {:.2} |",
        ms(median(condition)),
        ms(single.install(|| median(condition))),
    );
}

fn sample(rows: usize) -> Sample {
    let mut rng = StdRng::seed_from_u64(1);
    let mut sample = Sample {
        mag: Vec::with_capacity(rows),
        parallax: Vec::with_capacity(rows),
        over_error: Vec::with_capacity(rows),
    };

    for _ in 0..rows {
        let parallax = if rng.random_bool(0.2) {
            f64::NAN
        } else {
            rng.random_range(-1.0..5.0)
        };
        let error = rng.random_range(0.02..0.52);

        sample.mag.push(rng.random_range(8.0..21.0));
        sample.parallax.push(parallax);
        sample.over_error.push(parallax / error);
    }
    sample
}

fn median<T>(run: impl Fn() -> T) -> Duration {
    let mut times: Vec<Duration> = (0..REPEATS)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(run());
            start.elapsed()
        })
        .collect();

    times.sort();
    times[REPEATS / 2]
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}
