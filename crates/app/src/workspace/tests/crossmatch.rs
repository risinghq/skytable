use std::path::PathBuf;

use gpui::{TestAppContext, px, size};
use skytable_archive::fake::Archive;
use skytable_core::sample::{SampleColumn, Values, fits_plus};
use skytable_xmatch::{Error, Mode};

use super::archive::{press, replace, services, tables};
use super::{Opened, bounds, down, launch_with, open_files, settle, up};
use crate::text;
use crate::workspace::crossmatch::Outcome;

const ARCSEC: f64 = 1.0 / 3600.0;

const TABLE_A: &str = "menu-field-5";
const TABLE_B: &str = "menu-field-6";
const LON_B: &str = "menu-field-9";
const LAT_B: &str = "menu-field-10";

type Columns = Vec<(&'static str, Vec<f64>)>;

fn table_a() -> Columns {
    vec![
        ("id", vec![1.0, 2.0, 3.0, 4.0]),
        ("ra", vec![10.0, 50.0, 200.0, 120.0]),
        ("dec", vec![20.0, -30.0, 80.0, 0.0]),
    ]
}

fn table_b() -> Columns {
    vec![
        ("id", vec![11.0, 12.0, 13.0, 14.0]),
        ("ra", vec![10.0, 10.0, 50.0, 300.0]),
        (
            "dec",
            vec![
                20.0 + 0.5 * ARCSEC,
                20.0 - 0.8 * ARCSEC,
                -30.0 + 0.3 * ARCSEC,
                -60.0,
            ],
        ),
    ]
}

fn fits_file(name: &str, columns: Columns) -> (tempfile::TempDir, PathBuf) {
    let columns: Vec<_> = columns
        .into_iter()
        .map(|(name, values)| SampleColumn {
            name: name.into(),
            unit: Some("deg".into()),
            values: Values::F64(values),
        })
        .collect();

    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join(name);
    std::fs::write(&path, fits_plus(&columns, &[])).expect("the table is written");

    (folder, path)
}

fn start(cx: &mut TestAppContext, files: Vec<(&str, Columns)>) -> Opened {
    let mut want: Vec<String> = files.iter().map(|(name, _)| name.to_string()).collect();
    want.sort();
    let files = files
        .into_iter()
        .map(|(name, columns)| fits_file(name, columns))
        .collect();

    let mut opened = open_files(cx, files);
    opened.cx.simulate_resize(size(px(1600.0), px(1400.0)));
    settle(&mut opened.cx);
    assert_eq!(names(&mut opened), want, "every table opens");

    press(&mut opened, "crossmatch");

    opened
}

fn crossmatch(cx: &mut TestAppContext, a: Columns, b: Columns) -> Opened {
    let mut opened = start(cx, vec![("a.fits", a), ("b.fits", b)]);
    choose(&mut opened, TABLE_A, "menu-option-a.fits");
    choose(&mut opened, TABLE_B, "menu-option-b.fits");

    opened
}

fn choose(opened: &mut Opened, field: &'static str, option: &'static str) {
    press(opened, field);
    press(opened, option);
}

fn names(opened: &mut Opened) -> Vec<String> {
    let mut names = tables(opened);
    names.sort();

    names
}

fn outcome(opened: &mut Opened) -> Option<Outcome> {
    opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.crossmatch.outcome.clone()
    })
}

fn joined(opened: &mut Opened, columns: [&str; 2]) -> Vec<[Option<f64>; 2]> {
    opened.workspace.read_with(&opened.cx, |workspace, cx| {
        let doc = workspace.document().expect("the joined table is open");
        let table = &doc.read(cx).data.table;
        let values = columns.map(|name| {
            table
                .column(name)
                .unwrap_or_else(|| panic!("the joined table has {name}"))
                .values()
        });

        let mut rows: Vec<_> = (0..table.rows())
            .map(|row| {
                values
                    .each_ref()
                    .map(|values| Some(values[row]).filter(|v| v.is_finite()))
            })
            .collect();
        rows.sort_by(|x, y| x.partial_cmp(y).expect("comparable rows"));

        rows
    })
}

#[gpui::test]
fn each_mode_opens_its_joined_table(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        mode: Option<&'static str>,
        outer: bool,
        rows: usize,
        matches: usize,
        columns: [&'static str; 2],
        want: Vec<[Option<f64>; 2]>,
    }

    let cases = [
        Case {
            name: "best match per row of A",
            mode: None,
            outer: false,
            rows: 2,
            matches: 2,
            columns: ["id", "b_id"],
            want: vec![[Some(1.0), Some(11.0)], [Some(2.0), Some(13.0)]],
        },
        Case {
            name: "best match keeping the rows of A without one",
            mode: None,
            outer: true,
            rows: 4,
            matches: 2,
            columns: ["id", "b_id"],
            want: vec![
                [Some(1.0), Some(11.0)],
                [Some(2.0), Some(13.0)],
                [Some(3.0), None],
                [Some(4.0), None],
            ],
        },
        Case {
            name: "every pair",
            mode: Some("mode-all"),
            outer: false,
            rows: 3,
            matches: 3,
            columns: ["id", "b_id"],
            want: vec![
                [Some(1.0), Some(11.0)],
                [Some(1.0), Some(12.0)],
                [Some(2.0), Some(13.0)],
            ],
        },
        Case {
            name: "rows of A without a match",
            mode: Some("mode-unmatched"),
            outer: false,
            rows: 2,
            matches: 2,
            columns: ["id", "ra"],
            want: vec![[Some(3.0), Some(200.0)], [Some(4.0), Some(120.0)]],
        },
    ];

    for case in cases {
        let mut opened = crossmatch(cx, table_a(), table_b());
        if let Some(mode) = case.mode {
            press(&mut opened, mode);
        }
        if case.outer {
            press(&mut opened, "outer-join");
        }
        press(&mut opened, "run-crossmatch");

        let mode = match case.mode {
            None => Mode::Best,
            Some("mode-all") => Mode::All,
            Some(_) => Mode::Unmatched,
        };
        assert_eq!(
            outcome(&mut opened),
            Some(Outcome::Opened {
                name: "cruce-1".into(),
                rows: case.rows,
                mode,
                matches: case.matches,
                mirror: None,
            }),
            "{}",
            case.name
        );
        assert_eq!(
            names(&mut opened),
            ["a.fits", "b.fits", "cruce-1"],
            "{}: the result opens beside its sources",
            case.name
        );
        assert_eq!(
            joined(&mut opened, case.columns),
            case.want,
            "{}",
            case.name
        );
        bounds(&mut opened, "crossmatch-status");
    }
}

#[gpui::test]
fn the_joined_table_names_the_columns_of_b_with_the_prefix(cx: &mut TestAppContext) {
    let mut opened = crossmatch(cx, table_a(), table_b());
    replace(&mut opened, "prefix-input", "gaia");
    press(&mut opened, "run-crossmatch");

    let names = opened.workspace.read_with(&opened.cx, |workspace, cx| {
        let doc = workspace.document().expect("the joined table is open");
        let table = &doc.read(cx).data.table;

        table
            .columns()
            .iter()
            .map(|column| column.name.clone())
            .collect::<Vec<_>>()
    });

    assert_eq!(
        names,
        [
            "id",
            "ra",
            "dec",
            "gaia_id",
            "gaia_ra",
            "gaia_dec",
            "separation_gaia"
        ]
    );
}

#[gpui::test]
fn cancel_stops_the_run_and_opens_no_table(cx: &mut TestAppContext) {
    let mut opened = crossmatch(cx, table_a(), table_b());

    let run = bounds(&mut opened, "run-crossmatch").center();
    opened.cx.update(|window, cx| {
        window.dispatch_event(down(run), cx);
        window.dispatch_event(up(run), cx);
        window.draw(cx).clear(cx);
    });

    let cancel = bounds(&mut opened, "cancel-crossmatch").center();
    opened.cx.update(|window, cx| {
        window.dispatch_event(down(cancel), cx);
        window.dispatch_event(up(cancel), cx);
    });
    settle(&mut opened.cx);

    assert_eq!(outcome(&mut opened), Some(Outcome::Cancelled));
    assert_eq!(names(&mut opened), ["a.fits", "b.fits"], "no table opens");
    bounds(&mut opened, "run-crossmatch");
}

#[gpui::test]
fn a_bad_input_says_why_and_opens_no_table(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        a: Columns,
        radius: &'static str,
        prefix: &'static str,
        error: &'static str,
        message: String,
    }

    let mut repeated = table_a();
    repeated.push(("b_id", vec![0.0; 4]));

    let cases = [
        Case {
            name: "a radius of zero",
            a: table_a(),
            radius: "0",
            prefix: "b",
            error: "radius-error",
            message: text::BAD_RADIUS.into(),
        },
        Case {
            name: "a radius that is not a number",
            a: table_a(),
            radius: "uno",
            prefix: "b",
            error: "radius-error",
            message: text::BAD_RADIUS.into(),
        },
        Case {
            name: "an empty prefix",
            a: table_a(),
            radius: "1,0",
            prefix: " ",
            error: "prefix-error",
            message: text::NO_PREFIX.into(),
        },
        Case {
            name: "a prefix that repeats a column of A",
            a: repeated,
            radius: "1,0",
            prefix: "b",
            error: "prefix-error",
            message: text::crossmatch_error(&Error::Duplicate("b_id".into())),
        },
    ];

    for case in cases {
        let mut opened = crossmatch(cx, case.a, table_b());
        replace(&mut opened, "radius-input", case.radius);
        replace(&mut opened, "prefix-input", case.prefix);
        press(&mut opened, "run-crossmatch");

        let errors = opened.workspace.read_with(&opened.cx, |workspace, _| {
            let errors = &workspace.crossmatch.errors;
            [errors.radius.clone(), errors.prefix.clone()]
        });
        let shown = match case.error {
            "radius-error" => &errors[0],
            _ => &errors[1],
        };

        assert_eq!(shown.as_ref(), Some(&case.message), "{}", case.name);
        bounds(&mut opened, case.error);
        assert_eq!(outcome(&mut opened), None, "{}", case.name);
        assert_eq!(
            names(&mut opened),
            ["a.fits", "b.fits"],
            "{}: no table opens",
            case.name
        );
    }
}

#[gpui::test]
fn columns_picked_from_the_list_cross_a_table_without_sky_names(cx: &mut TestAppContext) {
    let plane = vec![
        ("id", vec![11.0, 12.0, 13.0, 14.0]),
        ("x", vec![10.0, 10.0, 50.0, 300.0]),
        (
            "y",
            vec![20.0 + 0.5 * ARCSEC, 0.0, -30.0 + 0.3 * ARCSEC, -60.0],
        ),
    ];
    let mut opened = crossmatch(cx, table_a(), plane);

    press(&mut opened, "run-crossmatch");

    let errors = opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.crossmatch.errors.columns[1].clone()
    });
    assert_eq!(
        errors,
        [
            Some(text::choose_column("longitud", "B")),
            Some(text::choose_column("latitud", "B")),
        ]
    );
    bounds(&mut opened, "menu-error-9");
    assert_eq!(names(&mut opened), ["a.fits", "b.fits"], "no table opens");

    choose(&mut opened, LON_B, "menu-option-x");
    choose(&mut opened, LAT_B, "menu-option-y");
    press(&mut opened, "run-crossmatch");

    assert_eq!(
        joined(&mut opened, ["id", "b_id"]),
        [[Some(1.0), Some(11.0)], [Some(2.0), Some(13.0)]]
    );
}

#[gpui::test]
fn a_closed_table_is_asked_for_again(cx: &mut TestAppContext) {
    let mut opened = start(
        cx,
        vec![
            ("a.fits", table_a()),
            ("b.fits", table_b()),
            ("c.fits", table_b()),
        ],
    );
    choose(&mut opened, TABLE_A, "menu-option-a.fits");
    choose(&mut opened, TABLE_B, "menu-option-c.fits");

    opened
        .workspace
        .update_in(&mut opened.cx, |workspace, window, cx| {
            let index = workspace
                .tables
                .iter()
                .position(|table| table.doc.read(cx).data.name == "c.fits")
                .expect("c.fits is open");
            workspace.close(index, window, cx);
        });
    settle(&mut opened.cx);
    press(&mut opened, "run-crossmatch");

    let error = opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.crossmatch.errors.tables[1].clone()
    });
    assert_eq!(error, Some(text::table_closed("B")));
    bounds(&mut opened, "menu-error-6");
    assert_eq!(names(&mut opened), ["a.fits", "b.fits"], "no table opens");
}

#[gpui::test]
fn one_open_table_asks_for_a_second_one_or_a_catalogue(cx: &mut TestAppContext) {
    let mut opened = start(cx, vec![("a.fits", table_a())]);

    assert!(opened.cx.debug_bounds("crossmatch-unavailable").is_none());
    press(&mut opened, "run-crossmatch");

    let error = opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.crossmatch.errors.tables[1].clone()
    });
    assert_eq!(error.as_deref(), Some(text::NO_TABLE_B));
    assert_eq!(outcome(&mut opened), None);
    assert_eq!(names(&mut opened), ["a.fits"], "no table opens");
}

/// One match, for the third row of table A.
const ANSWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<VOTABLE version="1.4"><RESOURCE type="results"><INFO name="QUERY_STATUS" value="OK"/><TABLE>
<FIELD name="angDist" datatype="double" unit="arcsec"/>
<FIELD name="skytable_row" datatype="int"/>
<FIELD name="skytable_ra" datatype="double"/>
<FIELD name="skytable_dec" datatype="double"/>
<FIELD name="Jmag" datatype="float" unit="mag"/>
<DATA><TABLEDATA>
<TR><TD>0.25</TD><TD>2</TD><TD>200</TD><TD>80</TD><TD>4.5</TD></TR>
</TABLEDATA></DATA></TABLE></RESOURCE></VOTABLE>"#;

fn against_vizier(cx: &mut TestAppContext, archive: &Archive) -> Opened {
    let files = vec![fits_file("a.fits", table_a())];
    let mut opened = launch_with(cx, files, services(archive));
    opened.cx.simulate_resize(size(px(1600.0), px(1400.0)));
    settle(&mut opened.cx);

    press(&mut opened, "crossmatch");
    press(&mut opened, "partner-vizier");

    opened
}

#[gpui::test]
fn a_vizier_catalogue_joins_the_rows_the_service_matched(cx: &mut TestAppContext) {
    let mut archive = Archive::start();
    let mock = archive.crossmatches(&[("cat2", "vizier:II/246/out")], 200, ANSWER);
    let mut opened = against_vizier(cx, &archive);

    press(&mut opened, "run-crossmatch");

    mock.assert();
    assert_eq!(
        joined(&mut opened, ["id", "b_Jmag"]),
        [[Some(3.0), Some(4.5)]]
    );
}

#[gpui::test]
fn a_catalogue_the_service_refuses_shows_its_message(cx: &mut TestAppContext) {
    const REFUSED: &str = r#"<VOTABLE><RESOURCE type="results">
<INFO name="QUERY_STATUS" value="ERROR">Unknown catalogue</INFO>
</RESOURCE></VOTABLE>"#;
    let mut archive = Archive::start();
    archive.crossmatches(&[("cat2", "vizier:nope")], 400, REFUSED);
    let mut opened = against_vizier(cx, &archive);
    replace(&mut opened, "catalogue-input", "nope");

    press(&mut opened, "run-crossmatch");

    bounds(&mut opened, "crossmatch-error");
    let error = skytable_archive::Error::Query {
        message: "Unknown catalogue".into(),
    };
    assert_eq!(
        outcome(&mut opened),
        Some(Outcome::Failed(text::xmatch_error(&error)))
    );
    assert_eq!(names(&mut opened), ["a.fits"], "no table opens");
}

/// Two rows a degree apart, so that one cone of a mirror covers them.
fn nearby() -> Columns {
    vec![
        ("id", vec![1.0, 2.0]),
        ("ra", vec![10.0, 11.0]),
        ("dec", vec![20.0, 20.0]),
    ]
}

fn cone_answer(after_the_table: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<VOTABLE version="1.4"><RESOURCE type="results"><TABLE>
<FIELD name="_RAJ2000" datatype="double" unit="deg"/>
<FIELD name="_DEJ2000" datatype="double" unit="deg"/>
<FIELD name="Jmag" datatype="float" unit="mag"/>
<DATA><TABLEDATA>
<TR><TD>11</TD><TD>20.0001</TD><TD>4.5</TD></TR>
<TR><TD>10.5</TD><TD>20</TD><TD>7.5</TD></TR>
</TABLEDATA></DATA></TABLE>{after_the_table}</RESOURCE></VOTABLE>"#
    )
}

/// The panel set to cross `a` with a VizieR catalogue while X-Match answers 503.
fn without_xmatch(cx: &mut TestAppContext, archive: &mut Archive, a: Columns) -> Opened {
    archive.crossmatches(&[("cat2", "vizier:II/246/out")], 503, "");
    let files = vec![fits_file("a.fits", a)];
    let mut opened = launch_with(cx, files, services(archive));
    opened.cx.simulate_resize(size(px(1600.0), px(1400.0)));
    settle(&mut opened.cx);

    press(&mut opened, "crossmatch");
    press(&mut opened, "partner-vizier");

    opened
}

#[gpui::test]
fn without_xmatch_a_mirror_supplies_the_catalogue(cx: &mut TestAppContext) {
    let mut archive = Archive::start();
    let mock = archive.mirrors_cone("II/246/out", 200, &cone_answer(""));
    let mut opened = without_xmatch(cx, &mut archive, nearby());

    press(&mut opened, "run-crossmatch");

    mock.assert();
    assert_eq!(
        joined(&mut opened, ["id", "b_Jmag"]),
        [[Some(2.0), Some(4.5)]]
    );
    assert!(
        matches!(
            outcome(&mut opened),
            Some(Outcome::Opened {
                mirror: Some(_),
                ..
            })
        ),
        "the status names the mirror"
    );
}

#[gpui::test]
fn a_mirror_that_cannot_stand_in_says_why(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        a: Columns,
        status: usize,
        body: String,
        requests: usize,
        message: String,
    }

    let refusal = r#"<VOTABLE><INFO name="Error" value="Table or Catalog not found"/></VOTABLE>"#;
    // VizieR reports an error after the overflow, because it stops its own query.
    let overflow = r#"<INFO name="QUERY_STATUS" value="OVERFLOW"/>
<INFO name="Error" value="(pipe) Request has been interrupted"/>
<INFO name="QUERY_STATUS" value="ERROR"/>"#;
    let wide = vec![
        ("id", vec![1.0, 2.0]),
        ("ra", vec![0.0, 40.0]),
        ("dec", vec![0.0, 0.0]),
    ];

    let cases = [
        Case {
            name: "the mirror does not have the catalogue",
            a: nearby(),
            status: 200,
            body: refusal.into(),
            requests: 1,
            message: text::mirror_error(&skytable_archive::Error::Query {
                message: "Table or Catalog not found".into(),
            }),
        },
        Case {
            name: "the mirror is down too",
            a: nearby(),
            status: 503,
            body: String::new(),
            requests: 1,
            message: text::mirror_error(&skytable_archive::Error::Status { status: 503 }),
        },
        Case {
            name: "the region holds more rows than the limit",
            a: nearby(),
            status: 200,
            body: cone_answer(overflow),
            requests: 1,
            message: text::mirror_crowded(200_000),
        },
        Case {
            name: "the table is wider than one cone",
            a: wide,
            status: 200,
            body: cone_answer(""),
            requests: 0,
            message: text::mirror_wide(20.0 + 1.0 / 3600.0, 5.0),
        },
    ];

    for case in cases {
        let mut archive = Archive::start();
        let mock = archive
            .mirrors_cone("II/246/out", case.status, &case.body)
            .expect(case.requests);
        let mut opened = without_xmatch(cx, &mut archive, case.a);

        press(&mut opened, "run-crossmatch");

        mock.assert();
        bounds(&mut opened, "crossmatch-error");
        assert_eq!(
            outcome(&mut opened),
            Some(Outcome::Failed(case.message)),
            "{}",
            case.name
        );
        assert_eq!(names(&mut opened), ["a.fits"], "{}", case.name);
    }
}
