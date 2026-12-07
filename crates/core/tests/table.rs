use skytable_core::select::Selection;
use skytable_core::table::{
    Column, Data, Direction, Precision, Table, TableError, Width, readable_unit, rounded, sort,
    visible,
};

fn real(name: &str, values: &[f64], precision: Precision) -> Column {
    Column {
        name: name.into(),
        unit: None,
        data: Data::Real {
            values: values.to_vec(),
            precision,
        },
    }
}

fn integer(name: &str, values: &[i64], null: Option<i64>) -> Column {
    Column {
        name: name.into(),
        unit: None,
        data: Data::Integer {
            values: values.to_vec(),
            null,
            width: Width::I64,
        },
    }
}

fn unsigned(name: &str, values: &[u64], null: Option<u64>) -> Column {
    Column {
        name: name.into(),
        unit: None,
        data: Data::Unsigned {
            values: values.to_vec(),
            null,
        },
    }
}

#[test]
fn summarises_columns_and_selections() {
    let column = real(
        "g",
        &[4.0, f64::NAN, 1.0, 3.0, 2.0, f64::INFINITY],
        Precision::Double,
    );
    let ids = integer("id", &[10, -1, 30, 40, 50, 60], Some(-1));

    let first_three = Selection::from_rows(6, [0, 1, 2]);
    let odd = Selection::from_rows(6, [1, 3, 5]);
    let nothing = Selection::from_rows(6, []);

    let cases = [
        ("all rows", &column, None, (4, 2, 1.0, 4.0, 2.5, 2.5)),
        (
            "selection with a missing value",
            &column,
            Some(&first_three),
            (2, 1, 1.0, 4.0, 2.5, 2.5),
        ),
        (
            "integers in a selection",
            &ids,
            Some(&first_three),
            (2, 1, 10.0, 30.0, 20.0, 20.0),
        ),
        ("integers", &ids, None, (5, 1, 10.0, 60.0, 38.0, 40.0)),
        (
            "selection that is mostly missing",
            &column,
            Some(&odd),
            (1, 2, 3.0, 3.0, 3.0, 3.0),
        ),
    ];

    for (name, column, selection, (count, missing, min, max, mean, median)) in cases {
        let stats = column.stats_within(selection);

        assert_eq!(
            (stats.count, stats.missing),
            (count, missing),
            "{name}: counts"
        );
        assert_eq!((stats.min, stats.max), (min, max), "{name}: range");
        assert_eq!((stats.mean, stats.median), (mean, median), "{name}: centre");
    }

    let empty = column.stats_within(Some(&nothing));
    assert_eq!((empty.count, empty.missing), (0, 0), "empty selection");
    assert!(
        empty.min.is_nan() && empty.median.is_nan(),
        "empty selection"
    );

    let table = Table::new(6, vec![column.clone(), ids.clone()]).expect("a valid table");
    assert_eq!(
        table.stats(Some(&first_three)),
        [
            column.stats_within(Some(&first_three)),
            ids.stats_within(Some(&first_three))
        ],
        "every column of the table"
    );
}

#[test]
fn sorts_with_missing_values_last() {
    let big = i64::MAX - 1;
    let cases = [
        (
            "reals ascending",
            real(
                "a",
                &[2.5, f64::NAN, -1.0, 2.5, -0.0, 10.0],
                Precision::Double,
            ),
            Direction::Ascending,
            vec![2, 4, 0, 3, 5, 1],
        ),
        (
            "reals descending keep ties in row order",
            real(
                "a",
                &[2.5, f64::NAN, -1.0, 2.5, -0.0, 10.0],
                Precision::Double,
            ),
            Direction::Descending,
            vec![5, 0, 3, 4, 2, 1],
        ),
        (
            "integers beyond double precision",
            integer("id", &[big, -1, big - 1, i64::MIN], Some(-1)),
            Direction::Ascending,
            vec![3, 2, 0, 1],
        ),
        (
            "unsigned descending",
            unsigned("id", &[5, u64::MAX, 0, 7], Some(0)),
            Direction::Descending,
            vec![1, 3, 0, 2],
        ),
    ];

    for (name, column, direction, want) in cases {
        assert_eq!(sort(&column, direction), want, "{name}");
    }
}

#[test]
fn adds_and_removes_columns() {
    let table =
        Table::new(2, vec![real("mag", &[1.0, 2.0], Precision::Single)]).expect("a valid table");

    let cases = [
        (
            "a new name",
            real("colour", &[0.5, 0.7], Precision::Double),
            Ok(vec!["mag", "colour"]),
        ),
        (
            "a name that differs only in case",
            real("MAG", &[0.5, 0.7], Precision::Double),
            Err(TableError::Duplicate("MAG".into())),
        ),
        (
            "a column of another length",
            real("colour", &[0.5], Precision::Double),
            Err(TableError::Length {
                name: "colour".into(),
                found: 1,
                rows: 2,
            }),
        ),
    ];

    for (name, column, want) in cases {
        let mut grown = table.clone();
        let names = grown.push(column).map(|()| {
            grown
                .columns()
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>()
        });

        assert_eq!(names, want, "{name}");
    }

    let mut grown = table.clone();
    grown
        .push(real("colour", &[0.5, 0.7], Precision::Double))
        .expect("a new column");
    grown.truncate(1);
    assert_eq!(grown, table, "truncating drops the added column");
}

#[test]
fn takes_rows_into_a_new_table() {
    let mut magnitude = real("g", &[10.0, 11.0, f64::NAN, 13.0], Precision::Single);
    magnitude.unit = Some("mag".into());
    let table = Table::new(
        4,
        vec![
            magnitude,
            integer("id", &[1, -1, 3, 4], Some(-1)),
            unsigned("n", &[5, 6, 7, 0], Some(0)),
        ],
    )
    .expect("a table");

    let cases = [
        ("some rows in a new order", vec![3, 1, 2]),
        ("every row", vec![0, 1, 2, 3]),
        ("no rows", vec![]),
    ];

    for (name, rows) in cases {
        let taken = table.take(&rows);

        assert_eq!(taken.rows(), rows.len(), "{name}: rows");
        for (column, from) in taken.columns().iter().zip(table.columns()) {
            assert_eq!(
                (&column.name, &column.unit),
                (&from.name, &from.unit),
                "{name}: {} keeps its name and unit",
                from.name
            );
            let cells: Vec<_> = rows.iter().map(|&row| from.cell(row as usize)).collect();
            let kept: Vec<_> = (0..rows.len()).map(|row| column.cell(row)).collect();
            assert_eq!(kept, cells, "{name}: {} keeps its cells", from.name);
        }
    }
}

#[test]
fn lists_the_rows_on_show() {
    let order = [3, 0, 2, 1];
    let selection = Selection::from_rows(4, [1, 3]);

    let cases = [
        ("file order", None, None, vec![0, 1, 2, 3]),
        ("sorted", Some(&order[..]), None, vec![3, 0, 2, 1]),
        ("selected only", None, Some(&selection), vec![1, 3]),
        (
            "sorted and selected",
            Some(&order[..]),
            Some(&selection),
            vec![3, 1],
        ),
    ];

    for (name, order, only, want) in cases {
        assert_eq!(visible(4, order, only), want, "{name}");
    }
}

#[test]
fn formats_cells() {
    let single = real(
        "g",
        &[f64::from(0.1_f32), 1.5e-6, f64::NAN, 0.0, -2.0e9],
        Precision::Single,
    );
    let double = real(
        "ra",
        &[56.123_456_789_012_34, 1.0e7, f64::NEG_INFINITY],
        Precision::Double,
    );
    let ids = integer("source_id", &[6_917_528_997_577_384_320, -1], Some(-1));
    let big = unsigned("n", &[u64::MAX], None);

    let cases = [
        ("single precision", &single, 0, Some("0.1")),
        ("small single", &single, 1, Some("1.5e-6")),
        ("missing single", &single, 2, None),
        ("zero", &single, 3, Some("0")),
        ("large negative", &single, 4, Some("-2e9")),
        ("double precision", &double, 0, Some("56.12345678901234")),
        ("large double", &double, 1, Some("1e7")),
        ("infinite is missing", &double, 2, None),
        ("integer", &ids, 0, Some("6917528997577384320")),
        ("integer null", &ids, 1, None),
        ("unsigned", &big, 0, Some("18446744073709551615")),
    ];

    for (name, column, row, want) in cases {
        assert_eq!(column.cell(row).as_deref(), want, "{name}");
        assert_eq!(column.is_missing(row), want.is_none(), "{name}: missing");
    }
}

#[test]
fn writes_units_for_reading() {
    let cases = [
        ("Gaia proper motion", "mas.yr**-1", "mas/yr"),
        ("velocity with a space", "km s-1", "km/s"),
        ("already readable", "km/s", "km/s"),
        ("plain", "deg", "deg"),
        ("quoted name", "'electron'.s**-1", "electron/s"),
        ("square", "arcsec**2", "arcsec²"),
        ("bracketed exponent", "deg.s**(-1)", "deg/s"),
        ("caret exponent", "m^2", "m²"),
        ("chained division", "erg/cm2/s", "erg/(cm²·s)"),
        ("only a negative power", "s**-1", "1/s"),
        ("a function of a unit", "log(cm.s**-2)", "log(cm/s²)"),
        ("a logarithmic unit", "[cm/s2]", "[cm/s²]"),
        ("a numeric factor stays", "10-7W", "10-7W"),
        ("a fractional power stays", "Hz**0.5", "Hz**0.5"),
        ("trimmed", " mag ", "mag"),
        ("empty", "", ""),
    ];

    for (name, unit, want) in cases {
        assert_eq!(readable_unit(unit), want, "{name}");
    }

    let column = Column {
        unit: Some("mas.yr**-1".into()),
        ..real("pmra", &[1.0], Precision::Double)
    };
    assert_eq!(column.label(), "pmra (mas/yr)", "the label reads the unit");
    assert_eq!(
        column.unit.as_deref(),
        Some("mas.yr**-1"),
        "the column keeps the file's text"
    );
}

#[test]
fn rounds_summaries_to_six_digits() {
    let cases = [
        ("decimals", 17.234_567_89, Some("17.2346")),
        ("trailing zeros trimmed", 2.5, Some("2.5")),
        ("whole number", 1_234_567.8, Some("1234568")),
        ("small", -0.000_123_456_78, Some("-0.000123457")),
        ("rounds up a digit", 9.999_999_6, Some("10")),
        ("large", 6.917_528_997_577_384e18, Some("6.91753e18")),
        ("tiny", 1.5e-6, Some("1.5e-6")),
        ("zero", 0.0, Some("0")),
        ("not a number", f64::NAN, None),
    ];

    for (name, value, want) in cases {
        assert_eq!(rounded(value).as_deref(), want, "{name}");
    }
}

#[test]
fn converts_integers_for_plots() {
    let ids = integer("n", &[3, -1, 5], Some(-1));
    let values = ids.values();

    assert_eq!(values[0], 3.0);
    assert!(values[1].is_nan());
    assert_eq!(values[2], 5.0);
}
