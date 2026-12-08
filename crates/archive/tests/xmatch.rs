use skytable_archive::fake::Archive;
use skytable_archive::{Cancel, Error, Selection, Upload};
use skytable_core::votable;

const ANSWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<VOTABLE version="1.4"><RESOURCE type="results"><INFO name="QUERY_STATUS" value="OK"/><TABLE>
<FIELD name="angDist" datatype="double" unit="arcsec"/>
<FIELD name="skytable_row" datatype="int"/>
<FIELD name="skytable_ra" datatype="double"/>
<FIELD name="skytable_dec" datatype="double"/>
<FIELD name="2MASS" datatype="char" arraysize="17"/>
<FIELD name="Jmag" datatype="float" unit="mag"/>
<DATA><TABLEDATA>
<TR><TD>0.25</TD><TD>2</TD><TD>84.68652</TD><TD>-2.60008</TD><TD>05384476-0236001</TD><TD>4.40</TD></TR>
</TABLEDATA></DATA></TABLE></RESOURCE></VOTABLE>"#;

const FAILED: &str = r#"<VOTABLE><RESOURCE type="results">
<INFO name="QUERY_STATUS" value="ERROR">Unknown catalogue: vizier:nope</INFO>
</RESOURCE></VOTABLE>"#;

fn upload<'a>(catalogue: &'a str, radius: f64, ra: &'a [f64], dec: &'a [f64]) -> Upload<'a> {
    Upload {
        catalogue,
        radius,
        selection: Selection::Best,
        ra,
        dec,
    }
}

#[test]
fn a_match_sends_the_form_the_service_reads_and_returns_its_votable() {
    let mut archive = Archive::start();
    let mock = archive.crossmatches(
        &[
            ("request", "xmatch"),
            ("RESPONSEFORMAT", "votable"),
            ("distMaxArcsec", "1.5"),
            ("selection", "best"),
            ("cat2", "vizier:II/246/out"),
            ("colRA1", "skytable_ra"),
            ("colDec1", "skytable_dec"),
        ],
        200,
        ANSWER,
    );
    let ra = [10.0, f64::NAN, 84.68652];
    let dec = [5.0, 1.0, -2.60008];

    let answer = archive
        .xmatch()
        .run(&upload(" II/246/out ", 1.5, &ra, &dec), &Cancel::new())
        .expect("an answer");

    mock.assert();
    let table = votable::read_bytes(&answer).expect("a VOTable").table;
    assert_eq!(table.rows(), 1);
    let row = table.column("skytable_row").expect("the uploaded row");
    assert_eq!(row.values()[..], [2.0]);
}

#[test]
fn a_refused_match_reports_the_service_message() {
    for status in [400, 200] {
        let mut archive = Archive::start();
        archive.crossmatches(&[("cat2", "vizier:nope")], status, FAILED);

        let error = archive
            .xmatch()
            .run(&upload("nope", 1.0, &[1.0], &[1.0]), &Cancel::new())
            .expect_err("a refused match");

        assert!(
            matches!(&error, Error::Query { message } if message == "Unknown catalogue: vizier:nope"),
            "status {status}: {error:?}"
        );
    }
}

#[test]
fn a_radius_the_service_refuses_is_not_sent() {
    let archive = Archive::start();

    for radius in [0.0, -1.0, 180.5, f64::NAN] {
        let error = archive
            .xmatch()
            .run(
                &upload("II/246/out", radius, &[1.0], &[1.0]),
                &Cancel::new(),
            )
            .expect_err("a refused radius");

        assert!(matches!(error, Error::Query { .. }), "{radius}: {error:?}");
    }
}
