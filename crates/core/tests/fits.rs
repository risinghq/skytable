use skytable_core::fits::{self, ReadError, TextProblem, WriteError};
use skytable_core::sample::{self, SampleColumn, Values};
use skytable_core::table::{Column, Data, Precision, Table, Width};

fn expected(values: &Values) -> Vec<f64> {
    match values {
        Values::F32(v) => v.iter().map(|&x| x.into()).collect(),
        Values::F64(v) => v.clone(),
        Values::I64 { values, .. } => values.iter().map(|&x| x as f64).collect(),
        Values::Text { .. } => Vec::new(),
    }
}

fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

#[test]
fn reads_a_gaia_shaped_file() {
    let columns = sample::gaia(50_000, 7);
    let table = fits::read_bytes(&sample::fits_plus(&columns, &[]))
        .expect("a readable file")
        .table;

    assert_eq!(table.rows(), 50_000);
    assert_eq!(table.columns().len(), columns.len());

    for (column, want) in table.columns().iter().zip(&columns) {
        let name = &want.name;
        let values = column.reals().expect("a real column");
        let want_values = expected(&want.values);
        let want_precision = match want.values {
            Values::F32(_) => Precision::Single,
            _ => Precision::Double,
        };

        assert_eq!(&column.name, name);
        assert_eq!(column.unit, want.unit, "{name}: unit");
        assert!(
            matches!(column.data, Data::Real { precision, .. } if precision == want_precision),
            "{name}: precision"
        );
        assert!(
            values.iter().zip(&want_values).all(|(&a, &b)| same(a, b)),
            "{name}: values"
        );

        let stats = column.stats();
        let finite: Vec<f64> = want_values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        let min = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);

        assert_eq!(stats.count, finite.len(), "{name}: count");
        assert_eq!(
            stats.missing,
            want_values.len() - finite.len(),
            "{name}: missing"
        );
        assert_eq!((stats.min, stats.max), (min, max), "{name}: range");
    }

    for name in ["bp_rp", "parallax", "teff_gspphot"] {
        let stats = table.column(name).expect("a sample column").stats();
        assert!(stats.missing > 0, "{name} has missing values");
    }
}

#[test]
fn reads_integer_and_skips_text_columns() {
    let ids = vec![4_295_806_720, -1, 6_917_528_997_577_384_320];
    let columns = vec![
        SampleColumn {
            name: "source_id".into(),
            unit: None,
            values: Values::I64 {
                values: ids.clone(),
                null: -1,
            },
        },
        SampleColumn {
            name: "designation".into(),
            unit: None,
            values: Values::Text {
                values: vec![
                    "Gaia DR3 1".into(),
                    "Gaia DR3 2".into(),
                    "Gaia DR3 3".into(),
                ],
                width: 28,
            },
        },
        SampleColumn {
            name: "phot_g_mean_mag".into(),
            unit: Some("mag".into()),
            values: Values::F32(vec![12.5, f32::NAN, 20.25]),
        },
    ];

    let table = fits::read_bytes(&sample::fits_plus(&columns, &[]))
        .expect("a readable file")
        .table;
    let names: Vec<&str> = table.columns().iter().map(|c| c.name.as_str()).collect();
    let source_id = table
        .column("SOURCE_ID")
        .expect("a column found by any case");
    let stats = source_id.stats();

    assert_eq!(names, ["source_id", "phot_g_mean_mag"]);
    assert_eq!(
        source_id.data,
        Data::Integer {
            values: ids,
            null: Some(-1),
            width: Width::I64,
        }
    );
    assert_eq!((stats.count, stats.missing), (2, 1));
    assert_eq!(
        (stats.min, stats.max),
        (4_295_806_720.0, 6_917_528_997_577_384_320.0)
    );
}

#[test]
fn rejects_files_without_a_table() {
    let cases: [(&str, Vec<u8>); 2] = [
        ("not fits", b"plain text".repeat(400)),
        ("primary only", sample::fits_plus(&[], &[])[..2880].to_vec()),
    ];

    for (name, bytes) in cases {
        let result = fits::read_bytes(&bytes);
        assert!(
            matches!(result, Err(ReadError::Fits(_) | ReadError::NoTable)),
            "{name}: {result:?}"
        );
    }
}

fn header(out: &mut Vec<u8>, cards: &[(&str, &str)]) {
    for (key, value) in cards {
        out.extend_from_slice(format!("{:<80}", format!("{key:<8}= {value}")).as_bytes());
    }

    out.extend_from_slice(format!("{:<80}", "END").as_bytes());
    out.resize(out.len().next_multiple_of(2880), b' ');
}

fn table_file(cards: &[(&str, &str)], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    header(
        &mut out,
        &[
            ("SIMPLE", "T"),
            ("BITPIX", "8"),
            ("NAXIS", "0"),
            ("EXTEND", "T"),
        ],
    );

    let mut table = vec![
        ("XTENSION", "'BINTABLE'"),
        ("BITPIX", "8"),
        ("NAXIS", "2"),
        ("PCOUNT", "0"),
        ("GCOUNT", "1"),
    ];
    table.extend_from_slice(cards);
    header(&mut out, &table);

    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(2880), 0);
    out
}

fn rows(values: &[&[u8]]) -> Vec<u8> {
    values.concat()
}

#[test]
fn reads_columns_after_empty_arrays() {
    let empty_array = [0u8; 8];
    let first = 1.5f32.to_be_bytes();
    let second = (-2.25f32).to_be_bytes();

    let cases = [
        (
            "variable-length array of length zero",
            "'PE(0)'",
            "12",
            rows(&[&empty_array, &first, &empty_array, &second]),
        ),
        ("zero repeat count", "'0E'", "4", rows(&[&first, &second])),
    ];

    for (name, form, width, data) in cases {
        let bytes = table_file(
            &[
                ("NAXIS1", width),
                ("NAXIS2", "2"),
                ("TFIELDS", "2"),
                ("TTYPE1", "'a'"),
                ("TFORM1", form),
                ("TTYPE2", "'b'"),
                ("TFORM2", "'E'"),
            ],
            &data,
        );

        let table = fits::read_bytes(&bytes)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .table;
        let names: Vec<&str> = table.columns().iter().map(|c| c.name.as_str()).collect();

        assert_eq!(names, ["b"], "{name}: columns");
        assert_eq!(
            table.columns()[0].reals(),
            Some(&[1.5, -2.25][..]),
            "{name}: values"
        );
    }
}

#[test]
fn reads_offset_integers_exactly() {
    let big = 1_234_567_890_123_456_789u64;
    let stored = |unsigned: u64| (unsigned ^ (1 << 63)).to_be_bytes();

    let cases = [
        (
            "unsigned 64-bit",
            "'K'",
            "8",
            "9223372036854775808",
            rows(&[&stored(big), &stored(u64::MAX)]),
            Data::Unsigned {
                values: vec![big, u64::MAX],
                null: None,
            },
        ),
        (
            "unsigned 16-bit",
            "'I'",
            "2",
            "32768",
            rows(&[&i16::MIN.to_be_bytes(), &i16::MAX.to_be_bytes()]),
            Data::Integer {
                values: vec![0, 65_535],
                null: None,
                width: Width::U16,
            },
        ),
        (
            "signed byte",
            "'B'",
            "1",
            "-128",
            rows(&[&[0], &[255]]),
            Data::Integer {
                values: vec![-128, 127],
                null: None,
                width: Width::I8,
            },
        ),
    ];

    for (name, form, width, zero, data, want) in cases {
        let bytes = table_file(
            &[
                ("NAXIS1", width),
                ("NAXIS2", "2"),
                ("TFIELDS", "1"),
                ("TTYPE1", "'id'"),
                ("TFORM1", form),
                ("TZERO1", zero),
            ],
            &data,
        );

        let table = fits::read_bytes(&bytes)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .table;

        assert_eq!(table.columns()[0].data, want, "{name}");
    }
}

#[test]
fn rejects_headers_the_file_cannot_hold() {
    let data = 1.5f32.to_be_bytes();

    let one_column = |rows| {
        table_file(
            &[
                ("NAXIS1", "4"),
                ("NAXIS2", rows),
                ("TFIELDS", "1"),
                ("TTYPE1", "'a'"),
                ("TFORM1", "'E'"),
            ],
            &data,
        )
    };

    type Expected = fn(&ReadError) -> bool;

    let cases: [(&str, Vec<u8>, Expected); 3] = [
        ("rows beyond the file", one_column("68719476736"), |e| {
            matches!(e, ReadError::TooLarge { .. })
        }),
        (
            "rows beyond the address space",
            one_column("1152921504606846976"),
            |e| matches!(e, ReadError::TooLarge { .. }),
        ),
        (
            "more columns than FITS allows",
            table_file(
                &[("NAXIS1", "0"), ("NAXIS2", "1"), ("TFIELDS", "1000")],
                &[],
            ),
            |e| matches!(e, ReadError::TooManyColumns { count: 1000 }),
        ),
    ];

    for (name, bytes, expected) in cases {
        let result = fits::read_bytes(&bytes);

        assert!(result.as_ref().is_err_and(expected), "{name}: {result:?}");
    }
}

#[test]
fn reads_a_table_without_columns() {
    let bytes = table_file(&[("NAXIS1", "0"), ("NAXIS2", "3"), ("TFIELDS", "0")], &[]);

    let table = fits::read_bytes(&bytes).expect("a readable file").table;

    assert_eq!((table.rows(), table.columns().len()), (3, 0));
}

#[test]
fn announces_truncated_query_results() {
    let columns = sample::gaia(10, 3);
    let with_xml = |xml: &str| {
        let mut out = Vec::new();
        header(
            &mut out,
            &[
                ("SIMPLE", "T"),
                ("BITPIX", "8"),
                ("NAXIS", "1"),
                ("NAXIS1", &xml.len().to_string()),
                ("EXTEND", "T"),
                ("VOTMETA", "T"),
            ],
        );
        out.extend_from_slice(xml.as_bytes());
        out.resize(out.len().next_multiple_of(2880), b' ');

        let file = sample::fits_plus(&columns, &[]);
        let extension = file
            .chunks(2880)
            .position(|block| block.starts_with(b"XTENSION"))
            .expect("a table extension");
        out.extend_from_slice(&file[extension * 2880..]);
        out
    };
    let archive = r#"<?xml version='1.0'?>
<VOTABLE version="1.4" xmlns="http://www.ivoa.net/xml/VOTable/v1.3">
<RESOURCE><TABLE name="sync" nrows="50000">
<PARAM arraysize="2" datatype="char" name="QUERY_STATUS" value="OK"/>
<PARAM arraysize="8" datatype="char" name="QUERY_STATUS" value="OVERFLOW"/>
<FIELD datatype="double" name="ra" unit="deg"/>
</TABLE></RESOURCE></VOTABLE>"#;

    let cases = [
        (
            "INFO with OVERFLOW",
            sample::fits_plus(&columns, &[("QUERY_STATUS", "OVERFLOW")]),
            true,
        ),
        (
            "INFO with OK",
            sample::fits_plus(&columns, &[("QUERY_STATUS", "OK")]),
            false,
        ),
        ("no status", sample::fits_plus(&columns, &[]), false),
        ("archive PARAM after OK", with_xml(archive), true),
        ("broken XML", with_xml("<VOTABLE><INFO name="), false),
        (
            "no VOTable header",
            table_file(&[("NAXIS1", "0"), ("NAXIS2", "1"), ("TFIELDS", "0")], &[]),
            false,
        ),
    ];

    for (name, bytes, want) in cases {
        let document = fits::read_bytes(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));

        assert_eq!(document.truncated, want, "{name}");
    }
}

fn column(name: &str, unit: Option<&str>, data: Data) -> Column {
    Column {
        name: name.into(),
        unit: unit.map(Into::into),
        data,
    }
}

fn integers(values: &[i64], null: Option<i64>, width: Width) -> Data {
    Data::Integer {
        values: values.to_vec(),
        null,
        width,
    }
}

fn reals(values: &[f64], precision: Precision) -> Data {
    Data::Real {
        values: values.to_vec(),
        precision,
    }
}

fn every_type() -> Table {
    let columns = vec![
        column(
            "u8",
            Some("adu"),
            integers(&[0, 255, 7], Some(255), Width::U8),
        ),
        column("i8", None, integers(&[-128, 127, 0], Some(-128), Width::I8)),
        column(
            "i16",
            None,
            integers(&[-32_768, 32_767, 5], None, Width::I16),
        ),
        column(
            "u16",
            None,
            integers(&[0, 65_535, 9], Some(65_535), Width::U16),
        ),
        column(
            "i32",
            None,
            integers(&[i32::MIN.into(), i32::MAX.into(), 0], Some(0), Width::I32),
        ),
        column(
            "u32",
            None,
            integers(&[0, u32::MAX.into(), 1], None, Width::U32),
        ),
        column(
            "source_id",
            None,
            integers(&[i64::MIN, i64::MAX, -1], Some(-1), Width::I64),
        ),
        column(
            "u64",
            None,
            Data::Unsigned {
                values: vec![0, u64::MAX, 3],
                null: Some(u64::MAX),
            },
        ),
        column(
            "phot_g_mean_mag",
            Some("mag"),
            reals(&[1.5, f64::NAN, -2.25], Precision::Single),
        ),
        column(
            "ra o'clock",
            Some("deg"),
            reals(&[0.1, 1e300, f64::INFINITY], Precision::Double),
        ),
    ];

    Table::new(3, columns).expect("columns of three rows")
}

fn picked(table: &Table, rows: &[usize]) -> Vec<String> {
    let pick = |values: &[f64]| rows.iter().map(|&row| values[row]).collect::<Vec<_>>();

    table
        .columns()
        .iter()
        .map(|column| {
            let data = match &column.data {
                Data::Real { values, precision } => reals(&pick(values), *precision),
                Data::Integer {
                    values,
                    null,
                    width,
                } => Data::Integer {
                    values: rows.iter().map(|&row| values[row]).collect(),
                    null: *null,
                    width: *width,
                },
                Data::Unsigned { values, null } => Data::Unsigned {
                    values: rows.iter().map(|&row| values[row]).collect(),
                    null: *null,
                },
            };

            format!(
                "{:?}",
                Column {
                    data,
                    ..(**column).clone()
                }
            )
        })
        .collect()
}

#[test]
fn writes_tables_that_read_back_the_same() {
    let table = every_type();

    let cases: [(&str, &[usize]); 3] = [
        ("all rows", &[0, 1, 2]),
        ("some rows in a chosen order", &[2, 0]),
        ("no rows", &[]),
    ];

    for (name, rows) in cases {
        let mut bytes = Vec::new();
        fits::write(&table, rows, &mut bytes).unwrap_or_else(|e| panic!("{name}: {e}"));

        let read = fits::read_bytes(&bytes)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .table;

        assert_eq!(bytes.len() % 2880, 0, "{name}: whole FITS blocks");
        assert_eq!(read.rows(), rows.len(), "{name}: rows");
        assert_eq!(
            picked(&read, &(0..rows.len()).collect::<Vec<_>>()),
            picked(&table, rows),
            "{name}: columns"
        );
    }
}

#[test]
fn refuses_tables_a_fits_header_cannot_hold() {
    let table = |name: &str, unit: Option<&str>, data: Data| {
        Table::new(2, vec![column(name, unit, data)]).expect("a column of two rows")
    };
    let small = || integers(&[1, 2], None, Width::I8);

    type Expected = fn(&WriteError) -> bool;

    let cases: [(&str, Table, Expected); 4] = [
        ("a name outside ASCII", table("año", None, small()), |e| {
            matches!(
                e,
                WriteError::Name {
                    problem: TextProblem::NotAscii,
                    ..
                }
            )
        }),
        (
            "a unit longer than a card",
            table("g", Some(&"m".repeat(69)), small()),
            |e| {
                matches!(
                    e,
                    WriteError::Unit {
                        problem: TextProblem::TooLong,
                        ..
                    }
                )
            },
        ),
        (
            "a value its width cannot store",
            table("g", None, integers(&[1, 200], None, Width::I8)),
            |e| matches!(e, WriteError::Range { value: 200, .. }),
        ),
        (
            "a null its width cannot store",
            table("g", None, integers(&[1, 2], Some(-1), Width::U16)),
            |e| matches!(e, WriteError::Range { value: -1, .. }),
        ),
    ];

    for (name, table, expected) in cases {
        let mut bytes = Vec::new();
        let result = fits::write(&table, &[0, 1], &mut bytes);

        assert!(result.as_ref().is_err_and(expected), "{name}: {result:?}");
    }
}
