use skytable_expr::{Column, Columns, Number};

const HYADES: [(&str, f64); 6] = [
    ("ra", 66.7),
    ("dec", 15.9),
    ("parallax", 21.0),
    ("pmra", 101.0),
    ("pmdec", -28.0),
    ("rv", 39.0),
];

#[test]
fn astrometry_gives_known_values() {
    let values: Vec<[f64; 1]> = HYADES.iter().map(|&(_, value)| [value]).collect();
    let mut columns = Columns::new(1);
    for ((name, _), value) in HYADES.iter().zip(&values) {
        columns
            .insert(*name, Column::Real(value))
            .expect("a Hyades column");
    }

    let cases = [
        (
            "Sgr A* galactic longitude",
            "gal_l(266.41683708, -29.00781056)",
            359.944,
            1e-3,
        ),
        (
            "Sgr A* galactic latitude",
            "gal_b(266.41683708, -29.00781056)",
            -0.046,
            1e-3,
        ),
        (
            "north galactic pole",
            "gal_b(192.85948, 27.12825)",
            90.0,
            1e-4,
        ),
        ("ICRS origin longitude", "gal_l(0, 0)", 96.337_272, 1e-6),
        (
            "separation over the pole",
            "sep(0, 89, 180, 89)",
            2.0,
            1e-12,
        ),
        ("separation at the pole", "sep(0, 90, 180, 89)", 1.0, 1e-12),
        ("pole points coincide", "sep(10, 90, 200, 90)", 0.0, 1e-12),
        (
            "separation across ra 0",
            "sep(359.9, 0, 0.1, 0)",
            0.2,
            1e-12,
        ),
        (
            "small separation",
            "sep(10, 20, 10, 20.0000001)",
            1e-7,
            1e-13,
        ),
        ("antipodes", "sep(0, 0, 180, 0)", 180.0, 1e-12),
        (
            "Hyades U",
            "uvw_u(ra, dec, parallax, pmra, pmdec, rv)",
            -41.285_94,
            1e-4,
        ),
        (
            "Hyades V",
            "uvw_v(ra, dec, parallax, pmra, pmdec, rv)",
            -19.280_24,
            1e-4,
        ),
        (
            "Hyades W",
            "uvw_w(ra, dec, parallax, pmra, pmdec, rv)",
            -2.122_86,
            1e-4,
        ),
        (
            "Hyades pm_l",
            "pm_l(ra, dec, pmra, pmdec)",
            85.348_306,
            1e-5,
        ),
        (
            "Hyades pm_b",
            "pm_b(ra, dec, pmra, pmdec)",
            60.833_105,
            1e-5,
        ),
        (
            "galactic proper motion keeps its size",
            "hypot(pm_l(ra, dec, pmra, pmdec), pm_b(ra, dec, pmra, pmdec)) - hypot(pmra, pmdec)",
            0.0,
            1e-12,
        ),
        (
            "ra after no time",
            "epoch_ra(ra, dec, parallax, pmra, pmdec, rv, 0) - ra",
            0.0,
            1e-12,
        ),
        (
            "dec after no time",
            "epoch_dec(ra, dec, parallax, pmra, pmdec, rv, 0) - dec",
            0.0,
            1e-12,
        ),
        (
            "ra after 1000 years",
            "epoch_ra(ra, dec, parallax, pmra, pmdec, rv, 1000)",
            66.729_146_083,
            1e-8,
        ),
        (
            "dec after 1000 years",
            "epoch_dec(ra, dec, parallax, pmra, pmdec, rv, 1000)",
            15.892_226_779,
            1e-8,
        ),
        (
            "a missing radial velocity counts as 0",
            "epoch_dec(ra, dec, parallax, pmra, pmdec, sqrt(-1), 1000) - epoch_dec(ra, dec, parallax, pmra, pmdec, 0, 1000)",
            0.0,
            0.0,
        ),
        (
            "no parallax drops the radial term",
            "epoch_ra(ra, dec, 0, pmra, pmdec, rv, 1000) - epoch_ra(ra, dec, parallax, pmra, pmdec, 0, 1000)",
            0.0,
            0.0,
        ),
    ];

    for (name, text, want, within) in cases {
        let got = evaluate(text, &columns);
        assert!(
            (got - want).abs() <= within,
            "{name}: {text} gave {got}, want {want} ± {within}"
        );
    }
}

#[test]
fn astrometry_is_missing_without_a_position_or_distance() {
    let columns = Columns::new(1);
    let cases = [
        ("declination above the pole", "gal_l(0, 91)"),
        ("missing right ascension", "sep(sqrt(-1), 0, 0, 0)"),
        ("zero parallax", "uvw_u(66.7, 15.9, 0, 101, -28, 39)"),
        ("negative parallax", "uvw_w(66.7, 15.9, -1, 101, -28, 39)"),
        (
            "missing radial velocity",
            "uvw_v(66.7, 15.9, 21, 101, -28, sqrt(-1))",
        ),
        ("missing proper motion", "pm_b(66.7, 15.9, sqrt(-1), -28)"),
        (
            "missing time",
            "epoch_ra(66.7, 15.9, 21, 101, -28, 39, sqrt(-1))",
        ),
    ];

    for (name, text) in cases {
        let got = evaluate(text, &columns);
        assert!(got.is_nan(), "{name}: {text} gave {got}, want missing");
    }
}

fn evaluate(text: &str, columns: &Columns) -> f64 {
    let number = Number::parse(text, columns).unwrap_or_else(|e| panic!("{text}: {e}"));
    number.evaluate()[0]
}
