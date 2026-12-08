use skytable_core::fits::ReadError;
use skytable_core::open;
use skytable_core::table::{Data, Precision, Width};

/// The shape of a CDS X-Match answer: the distance, the uploaded columns, then
/// the VizieR columns, with text and both sides' positions.
const XMATCH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<VOTABLE version="1.4" xmlns="http://www.ivoa.net/xml/VOTable/v1.3">
<RESOURCE type="results">
<INFO name="QUERY_STATUS" value="OK"/>
<TABLE>
<FIELD name="angDist" datatype="double" unit="arcsec"/>
<FIELD name="ra" datatype="double" unit="deg"/>
<FIELD name="dec" datatype="double" unit="deg"/>
<FIELD name="source_id" datatype="long"><VALUES null="-1"/></FIELD>
<FIELD name="2MASS" datatype="char" arraysize="17"/>
<FIELD name="RAJ2000" datatype="double" unit="deg"/>
<FIELD name="DEJ2000" datatype="double" unit="deg"/>
<FIELD name="Jmag" datatype="float" unit="mag"/>
<FIELD name="Qflg" datatype="short"/>
<FIELD name="ra" datatype="double" unit="deg"/>
<DATA><TABLEDATA>
<TR><TD>0.12</TD><TD>84.68</TD><TD>-2.60</TD><TD>7</TD><TD>05384414-0236000</TD><TD>84.6839</TD><TD>-2.6000</TD><TD>4.5</TD><TD>2</TD><TD>1.5</TD></TR>
<TR><TD>0.30</TD><TD>84.70</TD><TD>-2.61</TD><TD>-1</TD><TD>05384800-0236360</TD><TD>84.7000</TD><TD>-2.6100</TD><TD></TD><TD></TD><TD>NaN</TD></TR>
</TABLEDATA></DATA>
</TABLE>
</RESOURCE>
</VOTABLE>"#;

#[test]
fn reads_the_numeric_columns_of_a_tabledata_votable() {
    let table = open::read_bytes(XMATCH.as_bytes())
        .expect("a readable VOTable")
        .table;
    let names: Vec<&str> = table.columns().iter().map(|c| c.name.as_str()).collect();

    assert_eq!(table.rows(), 2);
    assert_eq!(
        names,
        [
            "angDist",
            "ra",
            "dec",
            "source_id",
            "RAJ2000",
            "DEJ2000",
            "Jmag",
            "Qflg",
            "ra_2"
        ],
        "text is left out and a repeated name is numbered"
    );

    let column = |name: &str| table.column(name).expect(name);
    assert_eq!(column("angDist").unit.as_deref(), Some("arcsec"));
    assert_eq!(column("RAJ2000").reals(), Some(&[84.6839, 84.7][..]));

    let Data::Real { values, precision } = &column("Jmag").data else {
        panic!("Jmag is real");
    };
    assert_eq!(*precision, Precision::Single);
    assert!(values[1].is_nan(), "a blank real cell is NaN");

    assert_eq!(
        column("source_id").data,
        Data::Integer {
            values: vec![7, -1],
            null: Some(-1),
            width: Width::I64
        },
        "the declared null marks the missing id"
    );
    assert!(column("source_id").is_missing(1));

    let Data::Integer {
        values,
        null,
        width,
    } = &column("Qflg").data
    else {
        panic!("Qflg is an integer");
    };
    assert_eq!(*width, Width::I16);
    assert_eq!(*null, Some(i16::MIN.into()), "a blank cell gets a null");
    assert_eq!(values, &[2, i16::MIN.into()]);
    assert!(column("Qflg").is_missing(1));
}

#[test]
fn reports_an_overflow_and_refuses_other_serializations() {
    let overflowed = XMATCH.replace(r#"value="OK""#, r#"value="OVERFLOW""#);
    let document = open::read_bytes(overflowed.as_bytes()).expect("a readable VOTable");
    assert!(document.truncated, "OVERFLOW marks the rows as cut short");

    let binary = r#"<VOTABLE><RESOURCE><TABLE><FIELD name="x" datatype="double"/>
        <DATA><BINARY2><STREAM encoding="base64">AAAA</STREAM></BINARY2></DATA>
        </TABLE></RESOURCE></VOTABLE>"#;
    assert!(matches!(
        open::read_bytes(binary.as_bytes()),
        Err(ReadError::Serialization(form)) if form == "BINARY2"
    ));

    let empty = "<VOTABLE><RESOURCE/></VOTABLE>";
    assert!(matches!(
        open::read_bytes(empty.as_bytes()),
        Err(ReadError::NoTable)
    ));
}
