use std::time::{Duration, Instant};

use palette::Oklch;
use skytable_core::fits;
use skytable_core::plot::{Density, Histogram, Ramp, Scale, View, shade};
use skytable_core::sample;
use skytable_core::select::{Interval, Lasso, Selection};
use skytable_core::table::{Direction, Table, sort, visible};

const WIDTH: usize = 760;
const HEIGHT: usize = 720;
const BINS: usize = 50;
const REPEATS: usize = 15;

fn main() {
    let dir = std::env::temp_dir().join("skytable-bench");
    std::fs::create_dir_all(&dir).expect("a scratch folder");

    println!(
        "| rows | file MB | load ms | stats ms | bin ms, both plots | lasso ms | recount ms, both plots | shade ms, both plots | selection stats ms | sort ms | filter ms | histogram ms | histogram with selection ms | range ms | selected |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");

    for rows in [50_000, 1_000_000] {
        let path = dir.join(format!("gaia-{rows}.fits"));
        std::fs::write(&path, sample::gaia_fits(rows, 1)).expect("the sample file");
        let size = std::fs::metadata(&path).expect("the sample file").len() as f64 / 1e6;

        let start = Instant::now();
        let table = fits::read_path(&path).expect("a readable sample").table;
        let load = start.elapsed();

        let stats_time = median(|| {
            std::hint::black_box(table.stats(None));
        });

        let cmd = columns(&table, "bp_rp", "phot_g_mean_mag");
        let sky = columns(&table, "ra", "dec");
        let views = (
            View {
                x: Scale::fit(cmd.0),
                y: Scale::fit(cmd.1),
            },
            View {
                x: Scale::fit(sky.0).reversed(),
                y: Scale::fit(sky.1).reversed(),
            },
        );

        let lasso = Lasso::new(circle(56.75, 24.12, 1.5, 240)).expect("a valid lasso");
        let lasso_time = median(|| {
            std::hint::black_box(lasso.select(sky.0, sky.1));
        });
        let selection = lasso.select(sky.0, sky.1);

        let bin_time = median(|| {
            std::hint::black_box(Density::new(cmd.0, cmd.1, views.0, WIDTH, HEIGHT));
            std::hint::black_box(Density::new(sky.0, sky.1, views.1, WIDTH, HEIGHT));
        });

        let densities = [
            Density::new(cmd.0, cmd.1, views.0, WIDTH, HEIGHT),
            Density::new(sky.0, sky.1, views.1, WIDTH, HEIGHT),
        ];
        let recount_time = median(|| {
            for density in &densities {
                std::hint::black_box(density.selected(&selection));
            }
        });

        let selected = densities.each_ref().map(|d| d.selected(&selection));
        let base = Ramp::new(Oklch::new(0.68, 0.02, 255.0), Oklch::new(0.24, 0.03, 260.0));
        let highlight = Ramp::new(Oklch::new(0.64, 0.17, 255.0), Oklch::new(0.42, 0.22, 262.0));
        let shade_time = median(|| {
            for (density, selected) in densities.iter().zip(&selected) {
                std::hint::black_box(shade(density.all(), selected, &base, &highlight));
            }
        });

        let selection_stats_time = median(|| {
            std::hint::black_box(table.stats(Some(&selection)));
        });

        let magnitude = table.column("phot_g_mean_mag").expect("a sample column");
        let sort_time = median(|| {
            std::hint::black_box(sort(magnitude, Direction::Descending));
        });

        let order = sort(magnitude, Direction::Descending);
        let filter_time = median(|| {
            std::hint::black_box(visible(rows, Some(&order), Some(&selection)));
        });

        let span = Scale::fit(cmd.1);
        let none = Selection::default();
        let histogram_time = median(|| {
            std::hint::black_box(Histogram::new(cmd.1, span.start, span.end, BINS, &none));
        });
        let histogram_selected_time = median(|| {
            std::hint::black_box(Histogram::new(
                cmd.1, span.start, span.end, BINS, &selection,
            ));
        });

        let range = Interval::new(span.value(0.4), span.value(0.6)).expect("a valid range");
        let range_time = median(|| {
            std::hint::black_box(range.select(cmd.1));
        });

        println!(
            "| {rows} | {size:.1} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            ms(load),
            ms(stats_time),
            ms(bin_time),
            ms(lasso_time),
            ms(recount_time),
            ms(shade_time),
            ms(selection_stats_time),
            ms(sort_time),
            ms(filter_time),
            ms(histogram_time),
            ms(histogram_selected_time),
            ms(range_time),
            selection.count(),
        );

        std::fs::remove_file(&path).ok();
    }

    println!(
        "\nGrids are {WIDTH} x {HEIGHT} cells. Histograms have {BINS} bins of phot_g_mean_mag, and the range holds its middle fifth. Every column but load is the median of {REPEATS} runs."
    );
}

fn columns<'a>(table: &'a Table, x: &str, y: &str) -> (&'a [f64], &'a [f64]) {
    let reals = |name: &str| {
        table
            .column(name)
            .and_then(|c| c.reals())
            .expect("a real sample column")
    };

    (reals(x), reals(y))
}

fn circle(x: f64, y: f64, radius: f64, vertices: usize) -> Vec<(f64, f64)> {
    (0..vertices)
        .map(|i| {
            let angle = i as f64 / vertices as f64 * std::f64::consts::TAU;
            (x + radius * angle.cos(), y + radius * angle.sin())
        })
        .collect()
}

fn median(mut run: impl FnMut()) -> Duration {
    let mut times: Vec<Duration> = (0..REPEATS)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .collect();

    times.sort();
    times[REPEATS / 2]
}

fn ms(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.0)
}
