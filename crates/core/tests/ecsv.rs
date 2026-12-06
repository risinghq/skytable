use skytable_core::ecsv;
use skytable_core::table::{Column, Data, Precision, Table, Width};

#[test]
fn writes_typed_csv_with_empty_missing_cells() {
    let column = |name: &str, unit: Option<&str>, data: Data| Column {
        name: name.into(),
        unit: unit.map(Into::into),
        data,
    };
    let table = Table::new(
        3,
        vec![
            column(
                "id",
                None,
                Data::Integer {
                    values: vec![3, -1, 40_000],
                    null: Some(-1),
                    width: Width::U16,
                },
            ),
            column(
                "g mag, \"corrected\"",
                Some("mag"),
                Data::Real {
                    values: vec![12.1, f64::NAN, 0.5],
                    precision: Precision::Single,
                },
            ),
            column(
                "ra",
                Some("deg"),
                Data::Real {
                    values: vec![0.1, f64::INFINITY, -1e-300],
                    precision: Precision::Double,
                },
            ),
            column(
                "flags",
                None,
                Data::Unsigned {
                    values: vec![u64::MAX, 0, 7],
                    null: Some(0),
                },
            ),
        ],
    )
    .expect("columns of three rows");

    let mut out = Vec::new();
    ecsv::write(&table, &[1, 0, 2], &mut out).expect("a written table");

    let want = [
        "# %ECSV 1.0",
        "# ---",
        "# delimiter: ','",
        "# datatype:",
        "# - {name: \"id\", datatype: uint16}",
        "# - {name: \"g mag, \\\"corrected\\\"\", unit: \"mag\", datatype: float32}",
        "# - {name: \"ra\", unit: \"deg\", datatype: float64}",
        "# - {name: \"flags\", datatype: uint64}",
        "# schema: astropy-2.0",
        "id,\"g mag, \"\"corrected\"\"\",ra,flags",
        ",,,",
        "3,12.1,0.1,18446744073709551615",
        "40000,0.5,-1e-300,7",
        "",
    ]
    .join("\n");

    assert_eq!(String::from_utf8(out).expect("UTF-8 text"), want);
}

#[test]
fn writes_a_quoted_empty_field_for_a_missing_cell_in_a_single_column() {
    let table = Table::new(
        3,
        vec![Column {
            name: "x".into(),
            unit: None,
            data: Data::Real {
                values: vec![1.0, f64::NAN, 2.0],
                precision: Precision::Double,
            },
        }],
    )
    .expect("one column of three rows");

    let mut out = Vec::new();
    ecsv::write(&table, &[0, 1, 2], &mut out).expect("a written table");

    let text = String::from_utf8(out).expect("utf-8");
    let data: Vec<&str> = text
        .lines()
        .skip_while(|line| *line != "x")
        .skip(1)
        .collect();

    assert_eq!(data, ["1.0", "\"\"", "2.0"], "one non-blank line per row");
}
