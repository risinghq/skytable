use std::time::{Duration, Instant};

use gpui::{Bounds, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, point, px};
use skytable_archive::Client;
use skytable_core::table::Stats;

use super::archive::{press, replace};
use super::plots::mouse_down;
use super::{Opened, bounds, document, down, drag, launch, settle, up};
use crate::plot;
use crate::theme::Ink;
use crate::workspace::archive::Outcome as Query;
use crate::workspace::crossmatch::Outcome as Joined;

const HEADER: Pixels = px(40.0);
const BORDER: Pixels = px(1.0);
const QUERY_TIMEOUT: Duration = Duration::from_secs(900);
const POLL: Duration = Duration::from_millis(500);

const X_AXIS: [&str; 2] = ["menu-field-0", "menu-field-2"];
const Y_AXIS: [&str; 2] = ["menu-field-1", "menu-field-3"];
const HISTOGRAM_COLUMN: &str = "menu-field-4";
const TABLE_A: &str = "menu-field-5";
const TABLE_B: &str = "menu-field-6";
const LON_B: &str = "menu-field-9";

struct Session {
    name: &'static str,
    opened: Opened,
    actions: usize,
    step: Option<(String, usize, Instant)>,
    steps: Vec<(String, usize, Duration)>,
    started: Instant,
}

impl Session {
    fn start(cx: &mut TestAppContext, name: &'static str) -> Session {
        let opened = launch(cx, Vec::new(), Client::gaia());

        Session {
            name,
            opened,
            actions: 0,
            step: None,
            steps: Vec::new(),
            started: Instant::now(),
        }
    }

    fn step(&mut self, name: &str) {
        self.close_step();
        self.step = Some((name.to_string(), self.actions, Instant::now()));
    }

    fn close_step(&mut self) {
        if let Some((name, from, at)) = self.step.take() {
            self.steps.push((name, self.actions - from, at.elapsed()));
        }
    }

    fn click(&mut self, selector: &'static str) {
        self.actions += 1;
        press(&mut self.opened, selector);
    }

    fn type_into(&mut self, selector: &'static str, typed: &str) {
        self.actions += 1;
        replace(&mut self.opened, selector, typed);
    }

    fn keys(&mut self, keys: &str) {
        self.actions += 1;
        self.opened.cx.simulate_keystrokes(keys);
        settle(&mut self.opened.cx);
    }

    fn choose(&mut self, field: &'static str, option: &str) {
        self.click(field);
        let selector: &'static str = format!("menu-option-{option}").leak();
        self.click(selector);
    }

    fn query(&mut self, adql: &str, limit: u64) -> usize {
        let empty = self.opened.cx.debug_bounds("archive-empty").is_some();
        self.click(if empty { "archive-empty" } else { "archive" });
        self.type_into("adql-input", adql);
        self.type_into("limit-input", &limit.to_string());
        self.click("run-query");
        self.wait_for_query()
    }

    fn wait_for_query(&mut self) -> usize {
        let deadline = Instant::now() + QUERY_TIMEOUT;

        loop {
            let outcome = self
                .opened
                .workspace
                .read_with(&self.opened.cx, |workspace, _| {
                    workspace.archive.outcome.clone()
                });
            match outcome {
                Some(Query::Opened {
                    rows, truncated, ..
                }) => {
                    assert_eq!(truncated, None, "{}: the result is complete", self.name);
                    settle(&mut self.opened.cx);
                    return rows;
                }
                Some(other) => panic!("{}: the query ended with {other:?}", self.name),
                None => {}
            }

            assert!(
                Instant::now() < deadline,
                "{}: the archive answered in time",
                self.name
            );
            std::thread::sleep(POLL);
            self.opened.cx.executor().advance_clock(POLL * 8);
            settle(&mut self.opened.cx);
        }
    }

    fn add_column(&mut self, name: &str, unit: Option<&str>, expression: &str) {
        self.type_into("column-name", name);
        if let Some(unit) = unit {
            self.type_into("column-unit", unit);
        }
        self.type_into("column-expression", expression);
        self.keys("enter");

        let added = self.read(|document| document.data.table.position(name).is_some());
        assert!(added, "{}: the column {name} is added", self.name);
    }

    fn filter(&mut self, condition: &str) {
        self.type_into("filter-input", condition);
        self.keys("enter");

        let applied = self.read(|document| document.filter.shown().is_some());
        assert!(applied, "{}: the filter {condition} is applied", self.name);
    }

    fn plot(&mut self, index: usize, x: &str, y: &str) {
        self.choose(X_AXIS[index], x);
        self.choose(Y_AXIS[index], y);
    }

    fn box_zoom(&mut self, index: usize, centre: (f64, f64), span: (f64, f64)) {
        let area = self.area(index);
        let view = self.read(|document| document.plots[index].view);
        let corner = |sign: f64| {
            let point = at(
                area,
                view,
                (
                    centre.0 + sign * span.0 / 2.0,
                    centre.1 + sign * span.1 / 2.0,
                ),
            );
            point.clamp(&area.origin, &area.bottom_right())
        };
        let (from, to) = (corner(-1.0), corner(1.0));

        self.actions += 1;
        let gesture = [mouse_down(from, Modifiers::shift(), 1), drag(to), up(to)];
        self.opened.cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            for event in gesture {
                window.dispatch_event(event, cx);
            }
        });
        settle(&mut self.opened.cx);

        let zoomed = self.read(|document| document.plots[index].view);
        assert_ne!(zoomed, view, "{}: the box zoomed in", self.name);
    }

    fn lasso(&mut self, index: usize, centre: (f64, f64), radius: (f64, f64)) -> usize {
        let area = self.area(index);
        let view = self.read(|document| document.plots[index].view);
        let ring: Vec<Point<Pixels>> = (0..=24)
            .map(|step| {
                let angle = f64::from(step) / 24.0 * std::f64::consts::TAU;
                let vertex = (
                    centre.0 + radius.0 * angle.cos(),
                    centre.1 + radius.1 * angle.sin(),
                );
                at(area, view, vertex)
            })
            .collect();

        self.actions += 1;
        let gesture = std::iter::once(down(ring[0]))
            .chain(ring.iter().map(|&vertex| drag(vertex)))
            .chain([up(ring[0])]);
        self.opened.cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            for event in gesture {
                window.dispatch_event(event, cx);
            }
        });
        settle(&mut self.opened.cx);

        self.read(|document| document.selection.count())
    }

    fn area(&mut self, index: usize) -> Bounds<Pixels> {
        let pane = bounds(&mut self.opened, ["plot-0", "plot-1"][index]);
        let drawing = Bounds::from_corners(
            point(pane.left() + BORDER, pane.top() + BORDER + HEADER),
            point(pane.right() - BORDER, pane.bottom() - BORDER),
        );
        plot::inset(drawing)
    }

    fn reveal(&mut self, panel: &'static str, target: &'static str) {
        let height = self
            .opened
            .cx
            .update(|window, _| window.viewport_size().height);

        for _ in 0..50 {
            if bounds(&mut self.opened, target).bottom() <= height {
                return;
            }
            self.actions += 1;
            let wheel = ScrollEvent {
                position: bounds(&mut self.opened, panel).center(),
                delta: ScrollDelta::Lines(point(0.0, -3.0)),
                ..ScrollEvent::default()
            };
            self.opened.cx.simulate_event(wheel);
            settle(&mut self.opened.cx);
        }

        panic!("{}: scrolling reveals {target}", self.name);
    }

    fn save_selection(&mut self, name: &str) {
        self.type_into("selection-name", name);
        self.keys("enter");
    }

    fn histogram_range(&mut self) -> String {
        let (shown, full) = self.read(|document| {
            let histogram = document.histogram.as_ref().expect("a histogram");
            (
                histogram.view,
                histogram.full().expect("the histogram's values"),
            )
        });
        let span = |scale: skytable_core::plot::Scale| {
            format!(
                "{:.2} to {:.2} ({:.1})",
                scale.low(),
                scale.high(),
                scale.high() - scale.low()
            )
        };

        format!("first view {}, every row {}", span(shown), span(full))
    }

    fn read<T>(&mut self, read: impl FnOnce(&crate::document::Document) -> T) -> T {
        let doc = document(&mut self.opened);
        doc.read_with(&self.opened.cx, |document, _| read(document))
    }

    fn column(&mut self, name: &str) -> usize {
        self.read(|document| {
            document
                .data
                .table
                .position(name)
                .unwrap_or_else(|| panic!("the column {name}"))
        })
    }

    fn selected_stats(&mut self, name: &str) -> Stats {
        let column = self.column(name);
        self.read(|document| {
            document
                .stats_of(&document.selection)
                .expect("the statistics of the selected rows")[column]
        })
    }

    fn keep_apart(&mut self, kept: &str) {
        self.type_into("selection-name", kept);
        self.click("combine-invert");
        self.keys("escape");
    }

    fn saved_stats(&mut self, saved: &str, name: &str) -> Stats {
        let column = self.column(name);
        self.read(|document| {
            let layer = document
                .layers
                .iter()
                .find(|layer| layer.name == saved)
                .unwrap_or_else(|| panic!("{saved} is drawn"));

            document
                .stats_of(&layer.rows)
                .unwrap_or_else(|| panic!("the statistics of {saved}"))[column]
        })
    }

    fn inks(&mut self) -> Vec<(String, Ink)> {
        self.read(|document| {
            document
                .layers
                .iter()
                .map(|layer| (layer.name.clone(), layer.ink))
                .collect()
        })
    }

    fn shown_stats(&mut self, name: &str) -> Stats {
        let column = self.column(name);
        self.read(|document| {
            *document
                .shown_stats(column)
                .expect("the statistics of the shown rows")
        })
    }

    fn report(&mut self, numbers: &[(&str, String, &str)]) {
        self.close_step();
        let mut lines = vec![format!(
            "## {}: {} actions in {:.1} s",
            self.name,
            self.actions,
            self.started.elapsed().as_secs_f64()
        )];
        lines.extend(self.steps.iter().map(|(name, actions, took)| {
            format!("step | {name} | {actions} | {:.2} s", took.as_secs_f64())
        }));
        lines.extend(
            numbers
                .iter()
                .map(|(name, got, want)| format!("number | {name} | {got} | {want}")),
        );
        eprintln!("{}", lines.join("\n"));
    }
}

fn at(area: Bounds<Pixels>, view: skytable_core::plot::View, (x, y): (f64, f64)) -> Point<Pixels> {
    let fx = view.x.fraction(x) as f32;
    let fy = view.y.fraction(y) as f32;
    point(
        area.left() + area.size.width * fx,
        area.top() + area.size.height * fy,
    )
}

fn stats(stats: &Stats) -> String {
    format!(
        "n {}, mean {:.3}, sd {:.3}, median {:.3}",
        stats.count, stats.mean, stats.std_dev, stats.median
    )
}

fn assert_near(name: &str, got: f64, want: f64, within: f64) {
    assert!(
        (got - want).abs() <= within,
        "{name}: got {got:.3}, want {want} ± {within}"
    );
}

#[gpui::test]
#[ignore = "queries the Gaia archive"]
fn m4_comoving_stars_give_the_cluster_parallax(cx: &mut TestAppContext) {
    let mut run = Session::start(cx, "M4 distance");

    run.step("cone search of 0.3° around M4");
    let rows = run.query(
        "SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', 245.897, -26.526, 0.3))",
        100_000,
    );

    run.step("plot pmdec against pmra");
    run.click("plot-settings");
    run.plot(1, "pmra", "pmdec");
    run.click("plot-settings");

    run.step("zoom on the overdensity");
    run.box_zoom(1, (-12.5, -19.0), (20.0, 20.0));

    run.step("lasso the overdensity and save it as comoving");
    let selected = run.lasso(1, (-12.5, -19.0), (2.5, 2.5));
    run.save_selection("comoving");

    run.step("invert it into the field");
    run.keep_apart("campo");

    run.step("histogram of parallax");
    run.click("plot-settings");
    run.reveal("settings-panel", HISTOGRAM_COLUMN);
    run.choose(HISTOGRAM_COLUMN, "parallax");

    run.step("read the parallax statistics of the cluster and the field");
    let parallax = run.saved_stats("comoving", "parallax");
    let field = run.saved_stats("campo", "parallax");
    let inks = run.inks();
    let histogram = run.read(|document| {
        let column = document.histogram.as_ref().expect("a histogram").column;
        document.data.table.columns()[column].name.clone()
    });
    let range = run.histogram_range();

    run.report(&[
        ("rows", rows.to_string(), "about 50 000"),
        ("selected", selected.to_string(), "the cluster"),
        ("histogram range", range, "the parallaxes, not the outliers"),
        ("parallax", stats(&parallax), "mean near 0.5 mas"),
        (
            "distance",
            format!("{:.2} kpc", 1.0 / parallax.mean),
            "about 1.85 kpc",
        ),
        ("field parallax", stats(&field), "a broad spread"),
    ]);
    assert_eq!(
        inks,
        [
            ("comoving".to_string(), Ink::Saved(0)),
            ("campo".to_string(), Ink::Saved(1)),
        ]
    );
    assert_eq!(histogram, "parallax");
    assert_near("M4 parallax", parallax.mean, 0.54, 0.1);
    assert!(
        field.std_dev > parallax.std_dev,
        "the field spreads wider than the cluster"
    );
}

#[gpui::test]
#[ignore = "queries the Gaia archive"]
fn the_hyades_clump_sits_on_a_tight_main_sequence(cx: &mut TestAppContext) {
    let mut run = Session::start(cx, "Hyades");

    run.step("query nearby stars with radial velocities");
    let rows = run.query(
        "SELECT ra, dec, pmra, pmdec, parallax, radial_velocity, bp_rp,
       phot_g_mean_mag + 5*log10(parallax/100) AS g_abs
FROM gaiadr3.gaia_source
WHERE parallax > 15 AND parallax_over_error > 5 AND radial_velocity IS NOT NULL",
        100_000,
    );

    run.step("filter the sky around the cluster");
    run.click("expressions");
    run.filter("ra > 50 && ra < 85 && dec > 0 && dec < 30");

    run.step("plot pmdec against pmra");
    run.click("plot-settings");
    run.plot(1, "pmra", "pmdec");
    run.click("plot-settings");

    run.step("zoom on the clump");
    run.box_zoom(1, (100.0, -28.0), (160.0, 160.0));

    run.step("lasso the clump");
    let selected = run.lasso(1, (100.0, -28.0), (30.0, 22.0));
    run.save_selection("hyades");

    run.step("invert it into the field");
    run.keep_apart("campo");

    run.step("plot g_abs against bp_rp");
    run.click("plot-settings");
    run.choose(Y_AXIS[0], "g_abs");

    run.step("histogram of parallax");
    run.reveal("settings-panel", HISTOGRAM_COLUMN);
    run.choose(HISTOGRAM_COLUMN, "parallax");
    let range = run.histogram_range();

    run.step("add the space velocities U, V and W");
    run.click("expressions");
    for (name, function) in [("U", "uvw_u"), ("V", "uvw_v"), ("W", "uvw_w")] {
        run.add_column(
            name,
            Some("km/s"),
            &format!("{function}(ra, dec, parallax, pmra, pmdec, radial_velocity)"),
        );
    }

    let parallax = run.saved_stats("hyades", "parallax");
    let field = run.saved_stats("campo", "parallax");
    let g_abs = run.saved_stats("hyades", "g_abs");
    let field_g_abs = run.saved_stats("campo", "g_abs");
    let [u, v, w] = ["U", "V", "W"].map(|name| run.saved_stats("hyades", name));
    run.report(&[
        ("rows", rows.to_string(), "about 60 000"),
        ("selected", selected.to_string(), "about 200"),
        ("histogram range", range, "the parallaxes, not the outliers"),
        ("parallax", stats(&parallax), "mean near 21 mas"),
        (
            "distance",
            format!("{:.1} pc", 1000.0 / parallax.mean),
            "about 47 pc",
        ),
        ("g_abs", stats(&g_abs), "a main sequence"),
        ("U", stats(&u), "mean near -42 km/s"),
        ("V", stats(&v), "mean near -19 km/s"),
        ("W", stats(&w), "mean near -1 km/s"),
        ("field parallax", stats(&field), "the field in the same sky"),
        ("field g_abs", stats(&field_g_abs), "for comparison"),
    ]);
    assert_near("Hyades parallax", parallax.mean, 21.0, 2.0);
    assert!(
        field.std_dev > parallax.std_dev,
        "the field spreads wider than the cluster"
    );
    assert_near("Hyades U", u.median, -42.0, 2.0);
    assert_near("Hyades V", v.median, -19.0, 2.0);
    assert_near("Hyades W", w.median, -1.0, 2.0);
    assert!(
        run.read(|document| document.plots[0].axes.y.inverted),
        "the g_abs the query computed grows downward"
    );
}

#[gpui::test]
#[ignore = "queries the Gaia archive"]
fn a_shifted_copy_matches_its_rows_at_the_offset(cx: &mut TestAppContext) {
    const SHIFT: f64 = 0.4;

    let mut run = Session::start(cx, "Crossmatch with a shifted copy");

    run.step("cone search of 0.05° around NGC 346");
    let rows = run.query(
        "SELECT source_id, ra, dec
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', 14.7708, -72.1758, 0.05))",
        100_000,
    );

    run.step("add ra shifted by 0.4 arcsec on the sky");
    run.click("expressions");
    run.add_column("ra_shift", Some("deg"), "ra + 0.4 / 3600 / cos(dec)");

    run.step("copy the table into a new one");
    run.click("export");
    run.click("create-table");

    let modes: [(&str, Option<&'static str>); 3] = [
        ("best match per row of A", None),
        ("all pairs", Some("mode-all")),
        ("rows of A without a match", Some("mode-unmatched")),
    ];
    let mut numbers = vec![("rows", rows.to_string(), "a few thousand")];
    let mut joined = Vec::new();
    let mut matched = None;

    run.click("crossmatch");
    for (index, (mode, selector)) in modes.into_iter().enumerate() {
        run.step(&format!("crossmatch: {mode}"));
        if index == 0 {
            run.choose(TABLE_A, "gaia-1.fits");
            run.choose(TABLE_B, "gaia-1-copia");
            run.choose(LON_B, "ra_shift");
        }
        if let Some(selector) = selector {
            run.click(selector);
        }
        run.reveal("crossmatch-panel", "run-crossmatch");
        run.click("run-crossmatch");

        let outcome = run
            .opened
            .workspace
            .read_with(&run.opened.cx, |workspace, _| {
                workspace.crossmatch.outcome.clone()
            });
        let Some(Joined::Opened { rows: count, .. }) = outcome else {
            panic!("{mode}: the crossmatch ended with {outcome:?}");
        };
        joined.push(count);
        numbers.push((
            mode,
            format!("{count} rows"),
            ["every row", "more than every row", "none"][index],
        ));

        if index == 0 {
            let separation = run.shown_stats("separation_b");
            run.click("crossmatch");

            run.step("add deltaRa and deltaDec and plot them");
            run.click("expressions");
            run.add_column(
                "deltaRa",
                Some("arcsec"),
                "3600 * (b_ra_shift - ra) * cos(dec)",
            );
            run.add_column("deltaDec", Some("arcsec"), "3600 * (b_dec - dec)");
            run.click("plot-settings");
            run.plot(1, "deltaRa", "deltaDec");
            run.click("plot-settings");

            run.step("lasso the true matches and save them");
            let selected = run.lasso(1, (SHIFT, 0.0), (0.02, 0.05));
            run.save_selection("true match");
            let delta_ra = run.selected_stats("deltaRa");
            let delta_dec = run.selected_stats("deltaDec");
            numbers.push(("separation_b", stats(&separation), "0.4 arcsec"));
            numbers.push(("true matches", selected.to_string(), "most rows"));
            numbers.push(("deltaRa of true matches", stats(&delta_ra), "0.4 arcsec"));
            numbers.push(("deltaDec of true matches", stats(&delta_dec), "0 arcsec"));
            matched = Some((separation, selected, delta_ra, delta_dec));
            run.click("crossmatch");
        }
    }

    run.report(&numbers);
    let (separation, selected, delta_ra, delta_dec) = matched.expect("the best match ran");
    assert_eq!(joined[0], rows, "every row of A has a best match");
    assert!(joined[1] > rows, "crowded rows have more than one pair");
    assert_eq!(joined[2], 0, "no row of A is left unmatched");
    assert_near("median separation", separation.median, SHIFT, 1e-3);
    assert!(
        selected * 100 > rows * 95,
        "most best matches are the true copy"
    );
    assert_near("deltaRa", delta_ra.mean, SHIFT, 1e-3);
    assert_near("deltaDec", delta_dec.mean, 0.0, 1e-3);
}

#[gpui::test]
#[ignore = "queries the Gaia archive"]
fn sigma_orionis_members_give_the_cluster_parallax(cx: &mut TestAppContext) {
    let mut run = Session::start(cx, "sigma Orionis");

    run.step("cone search of 30 arcmin around sigma Ori");
    let rows = run.query(
        "SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', 84.6865, -2.6, 0.5))",
        100_000,
    );

    run.step("add the total proper motion");
    run.click("expressions");
    run.add_column("pm", Some("mas/yr"), "hypot(pmra, pmdec)");

    run.step("filter on proper motion and parallax");
    run.filter("pm < 15 && parallax > 1.5 && parallax < 3.7");

    run.step("read the parallax statistics");
    let parallax = run.shown_stats("parallax");
    let passing = run.read(|document| document.filtered_rows());

    run.report(&[
        ("rows", rows.to_string(), "about 10 000"),
        ("passing", passing.to_string(), "281 in Caballero's members"),
        ("parallax", stats(&parallax), "mean 2.56, sd 0.29 mas"),
        (
            "distance",
            format!("{:.0} pc", 1000.0 / parallax.mean),
            "about 390 pc",
        ),
    ]);
    assert_near("sigma Orionis parallax", parallax.mean, 2.56, 0.3);
}

#[gpui::test]
#[ignore = "queries the Gaia archive"]
fn the_local_hr_diagram_holds_every_sequence(cx: &mut TestAppContext) {
    let mut run = Session::start(cx, "Local HR diagram");

    run.step("query stars within 100 pc");
    let rows = run.query(
        "SELECT source_id, ra, dec, parallax, phot_g_mean_mag, bp_rp, astrometric_excess_noise
FROM gaiadr3.gaia_source
WHERE parallax > 10 AND parallax_over_error > 10
  AND phot_bp_mean_flux_over_error > 10 AND phot_rp_mean_flux_over_error > 10",
        1_000_000,
    );

    run.step("add g_abs");
    run.click("expressions");
    run.add_column(
        "g_abs",
        Some("mag"),
        "phot_g_mean_mag + 5 * log10(parallax / 100)",
    );

    run.step("filter astrometric_excess_noise < 1");
    run.filter("astrometric_excess_noise < 1");

    run.step("plot g_abs against bp_rp");
    run.click("plot-settings");
    run.choose(Y_AXIS[0], "g_abs");

    let passing = run.read(|document| document.filtered_rows());
    let g_abs = run.shown_stats("g_abs");
    let inverted = run.read(|document| document.plots[0].axes.y.inverted);
    let white_dwarfs = {
        let (colour, magnitude) = (run.column("bp_rp"), run.column("g_abs"));
        run.read(|document| {
            let table = &document.data.table;
            let colour = table.columns()[colour].values();
            let magnitude = table.columns()[magnitude].values();
            let shown = document.filter.shown().expect("the filter").clone();
            shown
                .rows()
                .filter(|&row| colour[row] < 0.8 && magnitude[row] > 10.0)
                .count()
        })
    };

    run.report(&[
        ("rows", rows.to_string(), "about 300 000"),
        ("passing", passing.to_string(), "most rows"),
        (
            "g_abs",
            stats(&g_abs),
            "main sequence, giants, white dwarfs",
        ),
        (
            "white dwarf region",
            white_dwarfs.to_string(),
            "bp_rp < 0.8, g_abs > 10",
        ),
    ]);
    assert!(inverted, "magnitude grows downward");
    assert!(white_dwarfs > 1000, "the white dwarf sequence is there");
}
