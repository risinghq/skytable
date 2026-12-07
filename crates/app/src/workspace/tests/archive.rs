use std::net::TcpListener;
use std::time::Duration;

use gpui::{Modifiers, TestAppContext};
use skytable_archive::fake::{self, Archive};
use skytable_archive::{Client, Phase, Query};
use skytable_core::fits;
use skytable_core::table::{Column, Data, Precision, Table};

use super::{Opened, bounds, click, launch, settle};
use crate::text;
use crate::workspace::Side;
use crate::workspace::archive::Outcome;
use crate::workspace::archive::cone::{self, Cone};
use crate::workspace::archive::query::Step;

const ADQL: &str = "SELECT TOP 5 source_id, ra, dec FROM gaiadr3.gaia_source";
const FIRST_PAUSE: Duration = Duration::from_millis(250);

fn start(cx: &mut TestAppContext, client: Client) -> Opened {
    let mut opened = launch(cx, Vec::new(), client);
    let archive = bounds(&mut opened, "archive");
    click(&mut opened, archive.center(), Modifiers::none());

    opened
}

pub(super) fn press(opened: &mut Opened, selector: &'static str) {
    let at = bounds(opened, selector).center();
    click(opened, at, Modifiers::none());
}

pub(super) fn replace(opened: &mut Opened, selector: &'static str, typed: &str) {
    press(opened, selector);
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    opened.cx.simulate_keystrokes(select_all);
    opened.cx.simulate_keystrokes("backspace");
    opened.cx.simulate_input(typed);
    settle(&mut opened.cx);
}

fn wait(opened: &mut Opened, pause: Duration) {
    opened.cx.executor().advance_clock(pause);
    settle(&mut opened.cx);
}

fn adql(opened: &mut Opened) -> String {
    opened.workspace.read_with(&opened.cx, |workspace, cx| {
        workspace.archive.adql.read(cx).text().to_string()
    })
}

fn outcome(opened: &mut Opened) -> Option<Outcome> {
    opened
        .workspace
        .read_with(&opened.cx, |workspace, _| workspace.archive.outcome.clone())
}

fn step(opened: &mut Opened) -> Option<Step> {
    opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace
            .archive
            .running
            .as_ref()
            .map(|running| running.step)
    })
}

fn progress(opened: &mut Opened) -> Option<String> {
    opened.workspace.read_with(&opened.cx, |workspace, cx| {
        let now = cx.background_executor().now();
        workspace
            .archive
            .running
            .as_ref()
            .map(|running| running.detail(now))
    })
}

pub(super) fn tables(opened: &mut Opened) -> Vec<String> {
    opened.workspace.read_with(&opened.cx, |workspace, cx| {
        workspace
            .tables
            .iter()
            .map(|table| table.doc.read(cx).data.name.clone())
            .collect()
    })
}

fn truncated(opened: &mut Opened) -> bool {
    let doc = super::document(opened);
    doc.read_with(&opened.cx, |document, _| document.data.truncated)
}

#[gpui::test]
fn a_completed_query_opens_its_result_as_a_table(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        limit: Option<u64>,
        truncated: Option<u64>,
    }

    let cases = [
        Case {
            name: "under the default limit",
            limit: None,
            truncated: None,
        },
        Case {
            name: "at a typed limit",
            limit: Some(fake::RESULT_ROWS),
            truncated: Some(fake::RESULT_ROWS),
        },
    ];

    for case in cases {
        let mut archive = Archive::start();
        let mut opened = start(cx, archive.client());

        replace(&mut opened, "cluster-input", "M4");
        press(&mut opened, "find-cluster");
        let example = adql(&mut opened);
        if let Some(limit) = case.limit {
            replace(&mut opened, "limit-input", &limit.to_string());
        }

        archive.accepts(&example, case.limit.unwrap_or(Query::DEFAULT_LIMIT));
        archive.phases(&["EXECUTING", "COMPLETED"]);
        archive.serves("/results/result", 200, "application/fits", fake::RESULT);
        let delete = archive.deletes();

        press(&mut opened, "run-query");
        assert_eq!(
            step(&mut opened),
            Some(Step::Waiting(Phase::Executing)),
            "{}: the panel shows the phase",
            case.name
        );
        bounds(&mut opened, "cancel-query");

        wait(&mut opened, FIRST_PAUSE);
        assert_eq!(
            outcome(&mut opened),
            Some(Outcome::Opened {
                name: "gaia-1.fits".into(),
                rows: fake::RESULT_ROWS as usize,
                truncated: case.truncated,
            }),
            "{}: the result opened",
            case.name
        );
        assert_eq!(tables(&mut opened), ["gaia-1.fits"], "{}", case.name);
        assert_eq!(
            truncated(&mut opened),
            case.truncated.is_some(),
            "{}: the table knows it was cut off",
            case.name
        );
        assert_eq!(
            opened.cx.debug_bounds("query-truncated").is_some(),
            case.truncated.is_some(),
            "{}: the truncation warning",
            case.name
        );
        assert!(delete.matched(), "{}: the job was deleted", case.name);

        opened
            .workspace
            .update_in(&mut opened.cx, |workspace, window, cx| {
                workspace.toggle_side(Side::Archive, window, cx);
                workspace.toggle_side(Side::Archive, window, cx);
            });
        settle(&mut opened.cx);
        assert_eq!(
            adql(&mut opened),
            example,
            "{}: the query is kept",
            case.name
        );

        press(&mut opened, "export");
        press(&mut opened, "create-table");
        assert_eq!(
            tables(&mut opened),
            ["gaia-1.fits", "gaia-1-copia"],
            "{}: a copy is named without the file's extension",
            case.name
        );
    }
}

#[gpui::test]
fn a_failed_query_shows_why_and_opens_no_table(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        archive: fn(&mut Archive) -> Client,
        message: &'static str,
        deleted: bool,
    }

    let cases = [
        Case {
            name: "the archive rejects the query",
            archive: |archive| {
                archive.rejects(400, "application/xml", fake::REJECTED);
                archive.client()
            },
            message: "Encountered \" <REGULAR_IDENTIFIER> \"SELEC \"\"",
            deleted: false,
        },
        Case {
            name: "the job fails on the archive",
            archive: |archive| {
                archive.accepts(ADQL, Query::DEFAULT_LIMIT);
                archive.phases(&["ERROR"]);
                archive.serves("", 200, "text/xml", fake::JOB_ERROR.as_bytes());
                archive.client()
            },
            message: "1 unresolved identifiers: nosuchcol",
            deleted: true,
        },
        Case {
            name: "the connection closes",
            archive: |_| {
                let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
                let address = listener.local_addr().expect("a bound address");
                std::thread::spawn(move || drop(listener.accept()));

                Client::new(&format!("http://{address}/tap")).expect("a valid URL")
            },
            message: "No se pudo conectar con el archivo de Gaia",
            deleted: false,
        },
    ];

    for case in cases {
        let mut archive = Archive::start();
        let client = (case.archive)(&mut archive);
        let delete = archive.deletes();
        let mut opened = start(cx, client);

        replace(&mut opened, "adql-input", ADQL);
        opened.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-enter"
        } else {
            "ctrl-enter"
        });
        settle(&mut opened.cx);

        let shown = match outcome(&mut opened) {
            Some(Outcome::Failed(message)) => message,
            other => panic!("{}: got {other:?}, want a failure", case.name),
        };
        assert!(
            shown.contains(case.message),
            "{}: {shown:?} holds {:?}",
            case.name,
            case.message
        );
        bounds(&mut opened, "query-error");
        bounds(&mut opened, "run-query");
        assert!(tables(&mut opened).is_empty(), "{}: no table", case.name);
        assert_eq!(delete.matched(), case.deleted, "{}: job deleted", case.name);
    }
}

#[gpui::test]
fn a_long_rejection_scrolls_and_leaves_the_form_its_space(cx: &mut TestAppContext) {
    let expected: String = (1..=40)
        .map(|line| format!("    \"TOKEN_{line}\" ...\n"))
        .collect();
    let rejection = format!(
        r#"<VOTABLE version="1.2" xmlns="http://www.ivoa.net/xml/VOTable/v1.2">
<RESOURCE type="results">
<INFO name="QUERY_STATUS" value="ERROR">
Cannot parse query: Encountered "SELEC" at line 1, column 1.
Was expecting one of:
{expected}</INFO>
</RESOURCE>
</VOTABLE>"#
    );

    let mut archive = Archive::start();
    archive.rejects(400, "application/xml", &rejection);
    let mut opened = start(cx, archive.client());
    opened
        .cx
        .simulate_resize(crate::workspace::smallest_window());
    settle(&mut opened.cx);

    replace(&mut opened, "adql-input", ADQL);
    press(&mut opened, "run-query");
    assert!(
        matches!(outcome(&mut opened), Some(Outcome::Failed(message)) if message.contains("TOKEN_40")),
        "the whole rejection is kept"
    );

    let panel = bounds(&mut opened, "archive-panel");
    let shown = bounds(&mut opened, "query-outcome");
    assert!(
        shown.bottom() <= panel.bottom(),
        "the outcome {shown:?} ends inside the panel {panel:?}"
    );
    assert!(
        shown.size.height <= panel.size.height / 2.0,
        "the outcome {shown:?} leaves the form most of the panel {panel:?}"
    );
}

#[gpui::test]
fn cancel_stops_the_query_and_opens_no_table(cx: &mut TestAppContext) {
    let mut archive = Archive::start();
    archive.accepts(ADQL, Query::DEFAULT_LIMIT);
    archive.phases(&["EXECUTING"]);
    let delete = archive.deletes();
    let mut opened = start(cx, archive.client());

    replace(&mut opened, "adql-input", ADQL);
    press(&mut opened, "run-query");
    assert_eq!(step(&mut opened), Some(Step::Waiting(Phase::Executing)));
    assert_eq!(progress(&mut opened).as_deref(), Some("0 s"));

    wait(&mut opened, Duration::from_secs(3));
    assert_eq!(
        progress(&mut opened).as_deref(),
        Some("3 s"),
        "the panel counts the seconds while the job runs"
    );
    bounds(&mut opened, "query-progress");

    press(&mut opened, "cancel-query");
    assert_eq!(outcome(&mut opened), Some(Outcome::Cancelled));
    bounds(&mut opened, "run-query");

    wait(&mut opened, Duration::from_secs(1));
    assert!(delete.matched(), "the job was deleted at the next poll");
    assert!(tables(&mut opened).is_empty(), "no table");
    assert_eq!(outcome(&mut opened), Some(Outcome::Cancelled));
}

#[gpui::test]
fn a_magnitude_the_query_computes_is_measured_in_mag(cx: &mut TestAppContext) {
    struct Case {
        name: &'static str,
        column: &'static str,
        unit: Option<&'static str>,
        opened: Option<&'static str>,
    }

    let cases = [
        Case {
            name: "an absolute magnitude computed in the query",
            column: "g_abs",
            unit: None,
            opened: Some("mag"),
        },
        Case {
            name: "a unitless name ending in _mag",
            column: "G_MAG",
            unit: None,
            opened: Some("mag"),
        },
        Case {
            name: "a catalogue magnitude keeps its unit",
            column: "phot_g_mean_mag",
            unit: Some("mag"),
            opened: Some("mag"),
        },
        Case {
            name: "a column with another unit",
            column: "pm_abs",
            unit: Some("mas/yr"),
            opened: Some("mas/yr"),
        },
        Case {
            name: "a unitless column of another name",
            column: "ratio",
            unit: None,
            opened: None,
        },
    ];

    let columns = cases
        .iter()
        .map(|case| Column {
            name: case.column.into(),
            unit: case.unit.map(Into::into),
            data: Data::Real {
                values: vec![4.0, 5.0],
                precision: Precision::Double,
            },
        })
        .collect();
    let table = Table::new(2, columns).expect("a table");
    let mut result = Vec::new();
    fits::write(&table, &[0, 1], &mut result).expect("a FITS table");

    let mut archive = Archive::start();
    let mut opened = start(cx, archive.client());
    replace(&mut opened, "adql-input", ADQL);

    archive.accepts(ADQL, Query::DEFAULT_LIMIT);
    archive.phases(&["COMPLETED"]);
    archive.serves("/results/result", 200, "application/fits", &result);
    archive.deletes();

    press(&mut opened, "run-query");
    wait(&mut opened, FIRST_PAUSE);

    let doc = super::document(&mut opened);
    for case in cases {
        let unit = doc.read_with(&opened.cx, |document, _| {
            document
                .data
                .table
                .column(case.column)
                .map(|column| column.unit.clone())
        });
        assert_eq!(unit, Some(case.opened.map(Into::into)), "{}", case.name);
    }
}

#[gpui::test]
fn an_empty_query_or_a_bad_limit_sends_nothing(cx: &mut TestAppContext) {
    let archive = Archive::start();
    let mut opened = start(cx, archive.client());

    replace(&mut opened, "limit-input", "dos mil");
    press(&mut opened, "run-query");

    let errors = opened.workspace.read_with(&opened.cx, |workspace, _| {
        (
            workspace.archive.adql_error.clone(),
            workspace.archive.limit_error.clone(),
        )
    });
    assert_eq!(
        errors,
        (Some(text::NO_ADQL.into()), Some(text::bad_limit()))
    );
    assert_eq!(step(&mut opened), None, "nothing is sent");
    bounds(&mut opened, "adql-error");
    bounds(&mut opened, "limit-error");
}

#[gpui::test]
fn the_cone_form_writes_the_query(cx: &mut TestAppContext) {
    enum Act {
        Type(&'static str, &'static str),
        Press(&'static str),
    }

    struct Case {
        name: &'static str,
        acts: &'static [Act],
        adql: Option<Cone>,
        errors: Vec<String>,
    }

    let pleiades = cone::resolve("Pleiades").expect("a known cluster");
    let m67 = cone::resolve("M67").expect("a known cluster");
    let cases = [
        Case {
            name: "a known cluster by another name",
            acts: &[
                Act::Type("cluster-input", "pléyades"),
                Act::Press("find-cluster"),
            ],
            adql: Some(Cone {
                ra: pleiades.ra,
                dec: pleiades.dec,
                radius: pleiades.radius,
                parallax: None,
                ruwe: None,
            }),
            errors: Vec::new(),
        },
        Case {
            name: "a typed parallax cut stays when a cluster has none",
            acts: &[
                Act::Type("cone-parallax", "2"),
                Act::Type("cluster-input", "M67"),
                Act::Press("find-cluster"),
            ],
            adql: Some(Cone {
                ra: m67.ra,
                dec: m67.dec,
                radius: m67.radius,
                parallax: Some(2.0),
                ruwe: None,
            }),
            errors: Vec::new(),
        },
        Case {
            name: "the cut a cluster filled leaves with the next cluster",
            acts: &[
                Act::Type("cluster-input", "Hyades"),
                Act::Press("find-cluster"),
                Act::Type("cluster-input", "M67"),
                Act::Press("find-cluster"),
            ],
            adql: Some(Cone {
                ra: m67.ra,
                dec: m67.dec,
                radius: m67.radius,
                parallax: None,
                ruwe: None,
            }),
            errors: Vec::new(),
        },
        Case {
            name: "a typed cone with both cuts",
            acts: &[
                Act::Type("cone-ra", "10"),
                Act::Type("cone-dec", "−5"),
                Act::Type("cone-radius", "0,5"),
                Act::Type("cone-parallax", "2"),
                Act::Type("cone-ruwe", "1.4"),
                Act::Press("write-cone"),
            ],
            adql: Some(Cone {
                ra: 10.0,
                dec: -5.0,
                radius: 0.5,
                parallax: Some(2.0),
                ruwe: Some(1.4),
            }),
            errors: Vec::new(),
        },
        Case {
            name: "an unknown cluster",
            acts: &[
                Act::Type("cluster-input", "M99"),
                Act::Press("find-cluster"),
            ],
            adql: None,
            errors: vec![text::unknown_cluster("M99")],
        },
        Case {
            name: "a centre off the sky and no radius",
            acts: &[
                Act::Type("cone-ra", "400"),
                Act::Type("cone-dec", "0"),
                Act::Press("write-cone"),
            ],
            adql: None,
            errors: vec![text::BAD_RA.into(), text::BAD_CONE_RADIUS.into()],
        },
    ];

    for case in cases {
        let archive = Archive::start();
        let mut opened = start(cx, archive.client());

        for act in case.acts {
            match *act {
                Act::Type(selector, typed) => replace(&mut opened, selector, typed),
                Act::Press(selector) => press(&mut opened, selector),
            }
        }

        let errors = opened.workspace.read_with(&opened.cx, |workspace, _| {
            workspace.archive.cone.errors.clone()
        });
        assert_eq!(errors, case.errors, "{}: errors", case.name);
        assert_eq!(
            opened.cx.debug_bounds("cone-error").is_some(),
            !case.errors.is_empty(),
            "{}: the errors are shown",
            case.name
        );
        assert_eq!(
            adql(&mut opened),
            case.adql.map(|cone| cone.adql()).unwrap_or_default(),
            "{}: the ADQL box",
            case.name
        );
        assert_eq!(step(&mut opened), None, "{}: nothing is sent", case.name);
    }
}
