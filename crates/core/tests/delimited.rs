use skytable_core::fits::ReadError;
use skytable_core::table::{Data, Precision, Table, Width};
use skytable_core::{ecsv, open};

fn read(text: &str) -> Table {
    open::read_bytes(text.as_bytes())
        .expect("a readable text table")
        .table
}

fn names(table: &Table) -> Vec<&str> {
    table.columns().iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn an_exported_table_opens_again_unchanged() {
    let original = read(
        "# %ECSV 1.0\n# ---\n# delimiter: ','\n# datatype:\n\
         # - {name: source_id, datatype: uint64}\n\
         # - {name: 'ra', unit: deg, datatype: float64}\n\
         # - {name: g, unit: mag, datatype: float32}\n\
         # - {name: n, datatype: int16}\n\
         source_id,ra,g,n\n18446744073709551000,1.5,12.25,3\n7,,nan,\n",
    );
    let mut written = Vec::new();
    ecsv::write(&original, &[0, 1], &mut written).expect("a written table");

    let again = read(std::str::from_utf8(&written).expect("text"));

    assert_eq!(names(&again), ["source_id", "ra", "g", "n"]);
    assert_eq!(again.column("ra").unwrap().unit.as_deref(), Some("deg"));
    for (a, b) in original.columns().iter().zip(again.columns()) {
        assert_eq!([a.cell(0), a.cell(1)], [b.cell(0), b.cell(1)], "{}", a.name);
    }
    assert!(matches!(
        again.column("n").unwrap().data,
        Data::Integer {
            width: Width::I16,
            ..
        }
    ));
}

#[test]
fn reads_astropy_block_headers_and_space_delimiters() {
    let table = read(
        "# %ECSV 1.0\n# ---\n# datatype:\n# - name: name\n#   datatype: string\n\
         # - name: plx\n#   unit: mas\n#   datatype: float64\n#   description: parallax\n\
         # meta: !!omap\n# - {origin: test}\n# schema: astropy-2.0\n\
         name plx\n\"HD 1\" 2.5\nb \"\"\n",
    );

    assert_eq!(names(&table), ["plx"]);
    assert_eq!(table.column("plx").unwrap().unit.as_deref(), Some("mas"));
    assert_eq!(table.column("plx").unwrap().cell(0).as_deref(), Some("2.5"));
    assert_eq!(table.column("plx").unwrap().cell(1), None);
}

#[test]
fn infers_the_types_of_a_plain_csv_and_leaves_out_text() {
    let table = read("# from a spreadsheet\nid,name,ra,empty\n1,a,10.5,\n2,\"b, c\",,\n,d,NaN,\n");

    assert_eq!(names(&table), ["id", "ra"]);
    assert!(matches!(
        table.column("id").unwrap().data,
        Data::Integer { .. }
    ));
    assert!(matches!(
        table.column("ra").unwrap().data,
        Data::Real {
            precision: Precision::Double,
            ..
        }
    ));
    assert_eq!(table.column("id").unwrap().cell(2), None);
    assert_eq!(table.rows(), 3);
}

#[test]
fn reads_semicolons_with_decimal_commas_and_tabs() {
    let semicolons = read("ra;dec\r\n1,5;-2\r\n");
    let tabs = read("ra\tdec\n1.5\t-2\n");

    for table in [semicolons, tabs] {
        assert_eq!(table.column("ra").unwrap().cell(0).as_deref(), Some("1.5"));
        assert_eq!(table.column("dec").unwrap().cell(0).as_deref(), Some("-2"));
    }
}

#[test]
fn says_why_a_text_file_is_not_a_table() {
    assert!(matches!(
        open::read_bytes(b"# note\na,b\n1,2\n3\n"),
        Err(ReadError::Ragged { line: 4 })
    ));
    assert!(matches!(
        open::read_bytes(b"just some words\nand more\n"),
        Err(ReadError::NoNumbers)
    ));
    assert!(matches!(
        open::read_bytes(b"# %ECSV 1.0\n# ---\n# delimiter: ';'\na\n1\n"),
        Err(ReadError::Ecsv(_))
    ));
}
