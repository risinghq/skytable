use skytable_core::fits;
use skytable_core::plot::{Axes, Axis, Scale, View, defaults, period};
use skytable_core::sample::{self, SampleColumn, Values};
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

        assert_eq!(period(&table.columns()[0]), want, "{name} in {unit:?}");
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
    let cases = [
        (
            "padded",
            vec![0.0, f64::NAN, 100.0],
            Scale::new(-3.0, 103.0),
        ),
        ("one value", vec![5.0, 5.0], Scale::new(4.5, 5.5)),
        ("nothing finite", vec![f64::NAN], Scale::new(0.0, 1.0)),
    ];

    for (name, values, want) in cases {
        assert_eq!(Scale::fit(&values), want, "{name}");
    }
}
