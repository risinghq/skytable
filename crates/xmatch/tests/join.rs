mod support;

use skytable_core::table::{Column, Data, Precision, Table, Width};
use skytable_xmatch::{Error, Join, Matches, Mode, Pair, join};
use support::{arcsec, run, sky};

const GAIA: Join = Join {
    prefix: "gaia",
    separation: "separation",
    outer: false,
};

fn with(mut table: Table, name: &str, data: Data) -> Table {
    table
        .push(Column {
            name: name.to_string(),
            unit: None,
            data,
        })
        .unwrap();
    table
}

fn reals(table: &Table, name: &str) -> Vec<f64> {
    table.column(name).unwrap().values().into_owned()
}

fn same(left: &[f64], right: &[f64]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(l, r)| l == r || (l.is_nan() && r.is_nan()))
}

fn stars() -> (Table, Table) {
    let a = with(
        sky(&[(10.0, 10.0), (20.0, 10.0), (30.0, 10.0)]),
        "id",
        Data::Integer {
            values: vec![100, 200, 300],
            null: None,
            width: Width::I16,
        },
    );
    let b = with(
        sky(&[
            (30.0, 10.0 + arcsec(0.5)),
            (10.0, 10.0 + arcsec(0.25)),
            (10.0, 10.0 - arcsec(0.75)),
        ]),
        "source_id",
        Data::Integer {
            values: vec![i64::MIN, 4_295_098_368_000_000_001, 7],
            null: None,
            width: Width::I64,
        },
    );

    (a, b)
}

#[test]
fn an_inner_join_holds_the_a_columns_the_prefixed_b_columns_and_the_separation() {
    let (a, b) = stars();
    let matches = run(&a, &b, 1.0, Mode::Best).unwrap();
    let joined = join(&a, &b, &matches, &GAIA).unwrap();

    let names: Vec<&str> = joined.columns().iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ra",
            "dec",
            "id",
            "gaia_ra",
            "gaia_dec",
            "gaia_source_id",
            "separation"
        ]
    );
    assert_eq!(joined.rows(), 2);
    assert_eq!(reals(&joined, "id"), [100.0, 300.0]);
    assert_eq!(reals(&joined, "gaia_ra"), [10.0, 30.0]);
    assert_eq!(
        joined.column("gaia_source_id").unwrap().data,
        Data::Integer {
            values: vec![4_295_098_368_000_000_001, i64::MIN],
            null: None,
            width: Width::I64,
        }
    );

    let separation = joined.column("separation").unwrap();
    assert_eq!(separation.unit.as_deref(), Some("arcsec"));
    let Matches::Pairs(pairs) = matches else {
        panic!("best mode returned unmatched rows");
    };
    assert_eq!(
        reals(&joined, "separation"),
        pairs.iter().map(|p| p.separation).collect::<Vec<_>>()
    );
}

#[test]
fn an_outer_join_keeps_unmatched_rows_with_missing_b_cells() {
    let (a, b) = stars();
    let matches = run(&a, &b, 1.0, Mode::All).unwrap();
    let joined = join(
        &a,
        &b,
        &matches,
        &Join {
            outer: true,
            ..GAIA
        },
    )
    .unwrap();

    assert_eq!(reals(&joined, "id"), [100.0, 100.0, 200.0, 300.0]);
    assert!(same(
        &reals(&joined, "gaia_ra"),
        &[10.0, 10.0, f64::NAN, 30.0]
    ));
    assert!(joined.column("separation").unwrap().is_missing(2));
    assert!(!joined.column("separation").unwrap().is_missing(3));

    let source_id = joined.column("gaia_source_id").unwrap();
    assert_eq!(
        (0..4)
            .map(|row| source_id.is_missing(row))
            .collect::<Vec<_>>(),
        [false, false, true, false]
    );
    assert_eq!(source_id.cell(3), Some(i64::MIN.to_string()));
}

#[test]
fn a_missing_integer_cell_gets_a_null_its_column_does_not_use() {
    let cases = [
        (
            "keeps the column's null",
            Data::Integer {
                values: vec![5],
                null: Some(-1),
                width: Width::I32,
            },
            Data::Integer {
                values: vec![-1],
                null: Some(-1),
                width: Width::I32,
            },
        ),
        (
            "smallest value of the width",
            Data::Integer {
                values: vec![5],
                null: None,
                width: Width::I16,
            },
            Data::Integer {
                values: vec![i16::MIN.into()],
                null: Some(i16::MIN.into()),
                width: Width::I16,
            },
        ),
        (
            "first value the column skips",
            Data::Integer {
                values: vec![-128, -127, -125],
                null: None,
                width: Width::I8,
            },
            Data::Integer {
                values: vec![-126],
                null: Some(-126),
                width: Width::I8,
            },
        ),
        (
            "a wider width when every value is used",
            Data::Integer {
                values: (0..=255).collect(),
                null: None,
                width: Width::U8,
            },
            Data::Integer {
                values: vec![i16::MIN.into()],
                null: Some(i16::MIN.into()),
                width: Width::I16,
            },
        ),
        (
            "largest unsigned value",
            Data::Unsigned {
                values: vec![5],
                null: None,
            },
            Data::Unsigned {
                values: vec![u64::MAX],
                null: Some(u64::MAX),
            },
        ),
        (
            "first unsigned value the column skips",
            Data::Unsigned {
                values: vec![u64::MAX, 0, 1],
                null: None,
            },
            Data::Unsigned {
                values: vec![2],
                null: Some(2),
            },
        ),
        (
            "NaN in a real column",
            Data::Real {
                values: vec![5.0],
                precision: Precision::Single,
            },
            Data::Real {
                values: vec![f64::NAN],
                precision: Precision::Single,
            },
        ),
    ];

    let a = sky(&[(10.0, 10.0)]);
    let outer = Join {
        outer: true,
        ..GAIA
    };

    for (name, data, expected) in cases {
        let rows = data.len();
        let b = with(sky(&vec![(0.0, 0.0); rows]), "flag", data);

        let joined = join(&a, &b, &Matches::Pairs(vec![]), &outer).unwrap();
        let found = &joined.column("gaia_flag").unwrap().data;

        match (found, &expected) {
            (Data::Real { values, .. }, Data::Real { values: wanted, .. }) => {
                assert!(same(values, wanted), "{name}: {found:?}")
            }
            _ => assert_eq!(found, &expected, "{name}"),
        }
    }
}

#[test]
fn unmatched_rows_join_as_the_a_columns_alone() {
    let (a, b) = stars();
    let matches = run(&a, &b, 1.0, Mode::Unmatched).unwrap();
    let joined = join(&a, &b, &matches, &GAIA).unwrap();

    let names: Vec<&str> = joined.columns().iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["ra", "dec", "id"]);
    assert_eq!(reals(&joined, "id"), [200.0]);
}

#[test]
fn a_join_refuses_clashing_names_and_rows_outside_a_table() {
    let (a, b) = stars();
    let pair = |a, b| {
        Matches::Pairs(vec![Pair {
            a,
            b,
            separation: 0.0,
        }])
    };

    let cases = [
        (
            "separation named like an A column",
            pair(0, 0),
            Join {
                separation: "ID",
                ..GAIA
            },
            Error::Duplicate("ID".to_string()),
        ),
        (
            "prefixed B column named like an A column",
            pair(0, 0),
            Join {
                separation: "gaia_ra",
                ..GAIA
            },
            Error::Duplicate("gaia_ra".to_string()),
        ),
        ("row of A", pair(3, 0), GAIA, Error::Row { row: 3, rows: 3 }),
        ("row of B", pair(0, 5), GAIA, Error::Row { row: 5, rows: 3 }),
        (
            "unmatched row",
            Matches::Unmatched(vec![9]),
            GAIA,
            Error::Row { row: 9, rows: 3 },
        ),
    ];

    for (name, matches, options, expected) in cases {
        assert_eq!(join(&a, &b, &matches, &options), Err(expected), "{name}");
    }
}
