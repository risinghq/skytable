use skytable_core::fits;
use skytable_core::plot::{
    Axes, Axis, Counts, Gaussian, Histogram, Scale, View, defaults, period, sky,
};
use skytable_core::sample::{self, SampleColumn, Values};
use skytable_core::select::Selection;
use skytable_core::table::Table;

fn table(columns: &[SampleColumn]) -> Table {
    fits::read_bytes(&sample::fits_plus(columns, &[]))
        .expect("a readable sample")
        .table
}

fn column(name: &str, unit: Option<&str>, values: Vec<f64>) -> SampleColumn {
    SampleColumn {
        name: name.into(),
        unit: unit.map(Into::into),
        values: Values::F64(values),
    }
}

type Plot<'a> = (&'a str, bool, &'a str, bool);

fn names(table: &Table, axes: Axes) -> (String, bool, String, bool) {
    let name = |axis: Axis| table.columns()[axis.column].name.clone();

    (name(axes.x), axes.x.inverted, name(axes.y), axes.y.inverted)
}

#[test]
fn chooses_default_plots() {
    let varying = |offset: f64| (0..20).map(|i| i as f64 + offset).collect::<Vec<f64>>();
    let constant = vec![1.0; 20];

    let sky_only = vec![
        column("RAJ2000", Some("deg"), varying(0.0)),
        column("DEJ2000", Some("deg"), varying(1.0)),
        column("flux", Some("Jy"), varying(2.0)),
        column("flux_error", Some("Jy"), varying(3.0)),
        column("size", Some("arcsec"), varying(4.0)),
    ];
    let plain = vec![
        column("const", None, constant.clone()),
        column("a", None, varying(0.0)),
        column("b", Some("mag"), varying(1.0)),
        column("c", None, varying(2.0)),
    ];
    let errors_only = vec![
        column("x_err", None, varying(0.0)),
        column("e_y", None, varying(1.0)),
    ];

    let cases: [(&str, Table, Option<[Plot; 2]>); 6] = [
        (
            "Gaia",
            table(&sample::gaia(200, 1)),
            Some([
                ("bp_rp", false, "phot_g_mean_mag", true),
                ("ra", true, "dec", false),
            ]),
        ),
        (
            "galaxies",
            table(&sample::galaxies(200, 1)),
            Some([
                ("redshift", false, "mag_r", true),
                ("half_light_radius", false, "log_stellar_mass", false),
            ]),
        ),
        (
            "sky without photometry",
            table(&sky_only),
            Some([
                ("flux", false, "size", false),
                ("RAJ2000", true, "DEJ2000", false),
            ]),
        ),
        (
            "plain columns, a magnitude on y, a constant skipped",
            table(&plain),
            Some([("a", false, "b", true), ("c", false, "a", false)]),
        ),
        (
            "only error columns",
            table(&errors_only),
            Some([
                ("x_err", false, "e_y", false),
                ("x_err", false, "e_y", false),
            ]),
        ),
        (
            "one column",
            table(&[column("a", None, varying(0.0))]),
            None,
        ),
    ];

    for (name, table, want) in cases {
        let got = defaults(&table).map(|plots| plots.map(|axes| names(&table, axes)));
        let want = want.map(|plots| {
            plots.map(|(x, x_inverted, y, y_inverted)| {
                (x.to_string(), x_inverted, y.to_string(), y_inverted)
            })
        });

        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn wraps_only_longitudes_in_degrees() {
    let cases = [
        ("ra", Some("deg"), Some(360.0)),
        ("GLON", None, Some(360.0)),
        ("ra", Some("rad"), None),
        ("dec", Some("deg"), None),
        ("radius", Some("deg"), None),
    ];

    for (name, unit, want) in cases {
        let table = table(&[column(name, unit, vec![1.0, 2.0])]);

        assert_eq!(period(&table, 0), want, "{name} in {unit:?}");
    }
}

#[test]
fn finds_a_sky_pair_by_a_shared_suffix() {
    type Named<'a> = (&'a str, Option<&'a str>);
    type Case<'a> = (&'a str, Vec<Named<'a>>, Option<(&'a str, &'a str)>);
    let deg = Some("deg");
    let cases: [Case; 5] = [
        (
            "VizieR",
            vec![("RAdeg", deg), ("DEdeg", deg)],
            Some(("RAdeg", "DEdeg")),
        ),
        (
            "a calculated pair",
            vec![("ra_shift", deg), ("dec_shift", deg)],
            Some(("ra_shift", "dec_shift")),
        ),
        (
            "the plain pair first",
            vec![
                ("ra_shift", deg),
                ("dec_shift", deg),
                ("ra", deg),
                ("dec", deg),
            ],
            Some(("ra", "dec")),
        ),
        (
            "suffixes differ",
            vec![("ra_shift", deg), ("dec", deg)],
            None,
        ),
        (
            "no units",
            vec![("ra_shift", None), ("dec_shift", None)],
            None,
        ),
    ];

    for (name, columns, want) in cases {
        let samples: Vec<SampleColumn> = columns
            .iter()
            .map(|&(name, unit)| column(name, unit, vec![1.0, 2.0]))
            .collect();
        let table = table(&samples);
        let found = sky(&table);
        let got = found.map(|(x, y)| {
            let columns = table.columns();
            (columns[x].name.as_str(), columns[y].name.as_str())
        });

        assert_eq!(got, want, "{name}");
        if let Some((x, _)) = found {
            assert_eq!(period(&table, x), Some(360.0), "{name} wraps");
        }
    }
}

#[test]
fn zooms_around_a_point_and_pans() {
    let full = View {
        x: Scale::new(0.0, 10.0),
        y: Scale::new(20.0, 10.0),
    };

    let zoomed = full.zoomed((0.25, 0.5), 2.0);
    assert_eq!(
        zoomed.x,
        Scale::new(1.25, 6.25),
        "x keeps 2.5 under the cursor"
    );
    assert_eq!(
        zoomed.y,
        Scale::new(17.5, 12.5),
        "y keeps 15 under the cursor"
    );
    assert_eq!(zoomed.x.value(0.25), full.x.value(0.25));

    let panned = zoomed.panned((0.2, -0.4));
    assert_eq!(
        panned.x,
        Scale::new(0.25, 5.25),
        "content follows the pointer"
    );
    assert_eq!(panned.y, Scale::new(15.5, 10.5));

    assert_eq!(
        zoomed.zoomed((0.25, 0.5), 0.5),
        full,
        "zooming out undoes it"
    );
}

#[test]
fn fits_a_scale_to_finite_values() {
    let two_clumps = [vec![-1000.0, 1e9], vec![0.0; 1000], vec![100.0; 1000]].concat();
    let point_mass = [vec![0.0, 1000.0], vec![5.0; 5000]].concat();

    let cases = [
        (
            "padded",
            vec![0.0, f64::NAN, 100.0],
            Scale::new(-3.0, 103.0),
            Scale::new(-3.0, 103.0),
        ),
        (
            "one value",
            vec![5.0, 5.0],
            Scale::new(4.5, 5.5),
            Scale::new(4.5, 5.5),
        ),
        (
            "nothing finite",
            vec![f64::NAN],
            Scale::new(0.0, 1.0),
            Scale::new(0.0, 1.0),
        ),
        (
            "a small table keeps every row in the central span",
            vec![100.0, 0.0, 50.0],
            Scale::new(-3.0, 103.0),
            Scale::new(-3.0, 103.0),
        ),
        (
            "outliers stretch only the full span",
            two_clumps,
            Scale::new(-1000.0 - 0.03 * (1e9 + 1000.0), 1e9 + 0.03 * (1e9 + 1000.0)),
            Scale::new(-3.0, 103.0),
        ),
        (
            "a point mass centres the central span",
            point_mass,
            Scale::new(-30.0, 1030.0),
            Scale::new(4.5, 5.5),
        ),
    ];

    for (name, values, full, central) in cases {
        assert_eq!(Scale::fit(&values), full, "{name}: full");
        assert_eq!(Scale::fit_central(&values), central, "{name}: central");
    }
}

#[test]
fn bins_a_column_and_its_selection() {
    let values = [0.0, 0.5, 1.0, 1.5, 2.0, f64::NAN, 5.0, -1.0, f64::INFINITY];
    let picked = Selection::from_rows(values.len(), [1, 3, 5]);
    let field = Selection::from_rows(values.len(), [0, 2, 4, 6]);
    let none = Selection::default();

    let cases = [
        (
            "two bins over the data",
            0.0,
            2.0,
            vec![&picked],
            [2, 3],
            vec![[1, 1]],
            vec![1],
        ),
        (
            "a reversed span bins the same",
            2.0,
            0.0,
            vec![&picked],
            [2, 3],
            vec![[1, 1]],
            vec![1],
        ),
        (
            "values outside the span are left out",
            0.25,
            2.25,
            vec![&picked],
            [2, 2],
            vec![[1, 1]],
            vec![1],
        ),
        (
            "each selection is counted apart",
            0.0,
            2.0,
            vec![&field, &picked],
            [2, 3],
            vec![[1, 2], [1, 1]],
            vec![0, 1],
        ),
        (
            "an empty selection",
            0.0,
            2.0,
            vec![&none],
            [2, 3],
            vec![[0, 0]],
            vec![0],
        ),
        ("no selections", 0.0, 2.0, vec![], [2, 3], vec![], vec![]),
    ];

    for (name, from, to, selections, all, selected, missing_selected) in cases {
        let histogram = Histogram::new(&values, from, to, 2, &selections);

        assert_eq!(histogram.all(), all, "{name}: all");
        assert_eq!(histogram.layers(), selections.len(), "{name}: layers");
        for (layer, (selected, missing_selected)) in
            selected.iter().zip(&missing_selected).enumerate()
        {
            assert_eq!(
                histogram.selected(layer),
                selected,
                "{name}: selected in {layer}"
            );
            assert_eq!(
                histogram.missing_selected(layer),
                *missing_selected,
                "{name}: missing among the selected in {layer}"
            );
        }
        assert_eq!(histogram.missing(), 2, "{name}: missing");
        assert_eq!(
            (histogram.edge(0), histogram.edge(2)),
            (from.min(to), from.max(to)),
            "{name}: edges"
        );
    }
}

#[test]
fn bins_extreme_finite_values() {
    let values = [f64::MIN, f64::MIN / 4.0, 0.0, f64::MAX / 4.0, f64::MAX];
    let span = Scale::fit(&values);

    assert_eq!(span, Scale::new(f64::MIN, f64::MAX), "the fit stays finite");
    assert_eq!(span.fraction(0.0), 0.5, "fraction across the span");
    assert_eq!(span.value(1.0), f64::MAX, "value at the far end");
    assert_eq!(
        span.zoomed(0.5, 0.5),
        span,
        "zooming out stops at the finite ends"
    );
    assert_eq!(
        span.panned(0.25),
        Scale::new(f64::MIN, f64::MAX / 2.0),
        "a pan stops at the finite ends"
    );

    let histogram = Histogram::new(&values, span.start, span.end, 2, &[]);

    assert_eq!(histogram.all(), [2, 3], "every finite value is counted");
    assert_eq!(histogram.missing(), 0);
    assert_eq!(
        (histogram.edge(0), histogram.edge(1), histogram.edge(2)),
        (f64::MIN, 0.0, f64::MAX),
        "edges"
    );
}

#[test]
fn scales_counts_linearly_or_by_decade() {
    let cases = [
        (
            "linear",
            Counts::new(100, false),
            vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0],
        ),
        (
            "linear, whole rows only",
            Counts::new(1, false),
            vec![0.0, 1.0],
        ),
        (
            "logarithmic",
            Counts::new(1000, true),
            vec![1.0, 10.0, 100.0, 1000.0],
        ),
        (
            "logarithmic within one decade",
            Counts::new(3, true),
            vec![1.0, 2.0],
        ),
        (
            "normalised, fractions allowed",
            Counts::normalised(0.01, false),
            (0..=5).map(|step| f64::from(step) * 0.2).collect(),
        ),
        (
            "normalised, logarithmic down to the smallest share",
            Counts::normalised(0.002, true),
            vec![0.01, 0.1, 1.0],
        ),
    ];

    for (name, counts, want) in cases {
        assert_eq!(counts.ticks(5), want, "{name}: ticks");
        assert_eq!(
            counts.height(0.0),
            0.0,
            "{name}: an empty bin has no height"
        );

        let heights: Vec<f64> = want.iter().map(|&count| counts.height(count)).collect();
        assert!(
            heights.windows(2).all(|pair| pair[0] < pair[1]) && heights.iter().all(|&h| h < 1.0),
            "{name}: taller bins reach higher and stay inside the axis, {heights:?}"
        );
    }

    assert!(
        Counts::new(1000, true).height(1.0) > 0.0,
        "a single row stays visible on a log axis"
    );
}

#[test]
fn leaves_room_above_the_tallest_bin() {
    let cases = [
        ("linear", Counts::new(100, false), 100.0),
        ("logarithmic", Counts::new(1000, true), 1000.0),
        ("normalised", Counts::normalised(0.01, false), 1.0),
    ];

    for (name, counts, tallest) in cases {
        let roomy = counts.with_room(0.2);

        assert!(
            roomy.height(tallest) <= 0.8 + 1e-9,
            "{name}: the top fifth stays empty, got {}",
            roomy.height(tallest)
        );
        assert!(
            roomy.height(tallest) < counts.height(tallest),
            "{name}: bins get shorter to make room"
        );
    }
}

#[test]
fn fits_a_gaussian_to_bin_counts() {
    let curve = |peak: f64, mean: f64, sigma: f64| Gaussian { peak, mean, sigma };
    let sampled = |truth: Gaussian, from: f64, step: f64, bins: usize| {
        let centres: Vec<f64> = (0..bins).map(|i| from + step * i as f64).collect();
        let counts: Vec<f64> = centres.iter().map(|&x| truth.at(x)).collect();

        (centres, counts)
    };
    let skewed = (
        vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        vec![2.0, 30.0, 100.0, 30.0, 2.0, 0.0, 0.0, 40.0],
    );

    let cases = [
        (
            "an exact curve",
            sampled(curve(100.0, 0.7, 1.3), -5.0, 0.5, 21),
            Some(curve(100.0, 0.7, 1.3)),
        ),
        (
            "far from zero",
            sampled(curve(40.0, 1e6 + 0.1, 0.03), 1e6, 0.01, 21),
            Some(curve(40.0, 1e6 + 0.1, 0.03)),
        ),
        (
            "two filled bins",
            (vec![0.0, 1.0, 2.0], vec![5.0, 0.0, 5.0]),
            None,
        ),
    ];

    for (name, (centres, counts), want) in cases {
        let got = Gaussian::fit(&centres, &counts);

        match (got, want) {
            (Some(got), Some(want)) => {
                let close = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b.abs().max(1.0);
                assert!(
                    close(got.peak, want.peak)
                        && close(got.mean, want.mean)
                        && (got.sigma - want.sigma).abs() <= 1e-6 * want.sigma,
                    "{name}: got {got:?}, want {want:?}"
                );
            }
            (got, want) => assert_eq!(got, want, "{name}"),
        }
    }

    let (centres, counts) = skewed;
    let fitted = Gaussian::fit(&centres, &counts).expect("a peak with a far bump fits");
    assert!(
        (fitted.mean - 2.0).abs() < 0.1,
        "least squares follows the peak, not the moments: {fitted:?}"
    );
}

#[test]
fn bins_subnormal_values() {
    let tiny = f64::from_bits(1);
    let values = [-tiny, tiny];
    let span = Scale::fit(&values);

    assert!(
        span.fraction(tiny) > 0.5,
        "a subnormal span keeps its width"
    );

    let histogram = Histogram::new(&values, span.start, span.end, 2, &[]);

    assert_eq!(histogram.all(), [1, 1], "both subnormal values are counted");
    assert!(
        histogram.edge(0) < histogram.edge(1) && histogram.edge(1) < histogram.edge(2),
        "the bin edges are distinct"
    );
}
