mod support;

use skytable_xmatch::{Cancel, Error, Matches, Mode, Pair, Side, crossmatch, separation};
use support::{arcsec, run, side, sky};

fn haversine(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lon1, lat1) = (a.0.to_radians(), a.1.to_radians());
    let (lon2, lat2) = (b.0.to_radians(), b.1.to_radians());

    let h = ((lat2 - lat1) / 2.0).sin().powi(2)
        + lat1.cos() * lat2.cos() * ((lon2 - lon1) / 2.0).sin().powi(2);

    2.0 * h.sqrt().asin().to_degrees() * 3600.0
}

#[test]
fn known_pairs_match_at_their_great_circle_distance() {
    let cases = [
        ("across the RA wrap", (359.9999, 10.0), (0.0001, 10.0)),
        ("across the north pole", (0.0, 89.9999), (180.0, 89.9999)),
        ("at the north pole", (12.3, 90.0), (250.0, 89.99995)),
        ("across the south pole", (90.0, -89.9999), (270.0, -89.9999)),
        (
            "a tenth of a milliarcsecond",
            (10.0, 20.0),
            (10.0, 20.0 + arcsec(1e-4)),
        ),
        ("along the equator", (45.0, 0.0), (45.0 + arcsec(0.8), 0.0)),
    ];

    for (name, a, b) in cases {
        let expected = haversine(a, b);
        let found = run(&sky(&[a]), &sky(&[b]), 1.0, Mode::Best).unwrap();

        let Matches::Pairs(pairs) = found else {
            panic!("{name}: best mode returned unmatched rows");
        };
        assert_eq!(pairs.len(), 1, "{name}: {pairs:?}");
        assert_eq!((pairs[0].a, pairs[0].b), (0, 0), "{name}");
        assert!(
            (pairs[0].separation - expected).abs() <= 1e-9 * expected.max(1.0),
            "{name}: {} arcsec, expected {expected}",
            pairs[0].separation
        );
        assert_eq!(separation(a, b), Some(pairs[0].separation), "{name}");

        let outside = run(&sky(&[a]), &sky(&[b]), expected * 0.999, Mode::Best).unwrap();
        assert_eq!(
            outside,
            Matches::Pairs(vec![]),
            "{name}: matched outside the radius"
        );
    }
}

#[test]
fn each_mode_reports_its_rows() {
    let a = [(10.0, 10.0), (20.0, 10.0), (30.0, 10.0), (f64::NAN, 10.0)];
    let b = [
        (10.0, 10.0 + arcsec(1.5)),
        (10.0, 10.0 + arcsec(0.5)),
        (30.0, 10.0 - arcsec(1.0)),
        (20.0, 10.0 + arcsec(2.5)),
    ];
    let pair = |row_a: usize, row_b: usize| Pair {
        a: row_a,
        b: row_b,
        separation: separation(a[row_a], b[row_b]).unwrap(),
    };

    let cases = [
        (
            "best",
            Mode::Best,
            Matches::Pairs(vec![pair(0, 1), pair(2, 2)]),
        ),
        (
            "all, nearest first",
            Mode::All,
            Matches::Pairs(vec![pair(0, 1), pair(0, 0), pair(2, 2)]),
        ),
        ("unmatched", Mode::Unmatched, Matches::Unmatched(vec![1, 3])),
    ];

    for (name, mode, expected) in cases {
        assert_eq!(
            run(&sky(&a), &sky(&b), 2.0, mode).unwrap(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_tie_goes_to_the_first_row_of_b() {
    let a = sky(&[(10.0, 0.0)]);
    let b = sky(&[
        (10.0, arcsec(3.0)),
        (10.0, arcsec(1.0)),
        (10.0, -arcsec(1.0)),
    ]);

    let Matches::Pairs(all) = run(&a, &b, 2.0, Mode::All).unwrap() else {
        panic!("all mode returned unmatched rows");
    };
    assert_eq!(all.iter().map(|p| p.b).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(all[0].separation, all[1].separation);

    let Matches::Pairs(best) = run(&a, &b, 2.0, Mode::Best).unwrap() else {
        panic!("best mode returned unmatched rows");
    };
    assert_eq!(best, all[..1]);
}

#[test]
fn rows_without_a_position_never_match() {
    let a = sky(&[
        (f64::NAN, 10.0),
        (10.0, f64::NAN),
        (10.0, 91.0),
        (f64::INFINITY, 10.0),
        (10.0, 10.0),
        (20.0, 20.0),
    ]);
    let b = sky(&[
        (f64::NAN, 10.0),
        (10.0, f64::NAN),
        (10.0, 91.0),
        (f64::INFINITY, 10.0),
        (10.0, 10.0),
        (20.0, f64::NAN),
    ]);

    assert_eq!(
        run(&a, &b, 3600.0, Mode::Best).unwrap(),
        Matches::Pairs(vec![Pair {
            a: 4,
            b: 4,
            separation: 0.0
        }])
    );
    assert_eq!(
        run(&a, &b, 3600.0, Mode::Unmatched).unwrap(),
        Matches::Unmatched(vec![0, 1, 2, 3, 5])
    );
    assert_eq!(separation((f64::NAN, 10.0), (10.0, 10.0)), None);
}

#[test]
fn a_cancelled_match_stops() {
    let table = sky(&[(10.0, 10.0)]);
    let cancel = Cancel::new();
    cancel.cancel();

    for mode in [Mode::Best, Mode::All, Mode::Unmatched] {
        assert_eq!(
            crossmatch(&side(&table), &side(&table), 1.0, mode, &cancel),
            Err(Error::Cancelled)
        );
    }
}

#[test]
fn bad_requests_are_refused() {
    let table = sky(&[(10.0, 10.0)]);
    let unknown = Side {
        table: &table,
        lon: "ra",
        lat: "dej2000",
    };
    let cancel = Cancel::new();

    let cases = [
        (
            "unknown column",
            unknown,
            1.0,
            Error::Column("dej2000".to_string()),
        ),
        ("zero radius", side(&table), 0.0, Error::Radius(0.0)),
        ("negative radius", side(&table), -1.0, Error::Radius(-1.0)),
        (
            "infinite radius",
            side(&table),
            f64::INFINITY,
            Error::Radius(f64::INFINITY),
        ),
    ];

    for (name, a, radius, expected) in cases {
        assert_eq!(
            crossmatch(&a, &side(&table), radius, Mode::Best, &cancel),
            Err(expected),
            "{name}"
        );
    }

    assert!(matches!(
        crossmatch(&side(&table), &side(&table), f64::NAN, Mode::Best, &cancel),
        Err(Error::Radius(radius)) if radius.is_nan()
    ));
}
