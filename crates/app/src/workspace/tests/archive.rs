use std::net::TcpListener;
use std::time::Duration;

use gpui::{Modifiers, TestAppContext};
use skytable_archive::fake::{self, Archive};
use skytable_archive::{Client, Phase};

use super::{Opened, bounds, click, launch, settle};
use crate::text;
use crate::workspace::Side;
use crate::workspace::archive::Outcome;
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

        press(&mut opened, "query-example");
        let example = adql(&mut opened);
        if let Some(limit) = case.limit {
            replace(&mut opened, "limit-input", &limit.to_string());
        }

        archive.accepts(&example, case.limit.unwrap_or(2000));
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
                archive.accepts(ADQL, 2000);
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
fn cancel_stops_the_query_and_opens_no_table(cx: &mut TestAppContext) {
    let mut archive = Archive::start();
    archive.accepts(ADQL, 2000);
    archive.phases(&["EXECUTING"]);
    let delete = archive.deletes();
    let mut opened = start(cx, archive.client());

    replace(&mut opened, "adql-input", ADQL);
    press(&mut opened, "run-query");
    assert_eq!(step(&mut opened), Some(Step::Waiting(Phase::Executing)));

    press(&mut opened, "cancel-query");
    assert_eq!(outcome(&mut opened), Some(Outcome::Cancelled));
    bounds(&mut opened, "run-query");

    wait(&mut opened, FIRST_PAUSE);
    assert!(delete.matched(), "the job was deleted");
    assert!(tables(&mut opened).is_empty(), "no table");
    assert_eq!(outcome(&mut opened), Some(Outcome::Cancelled));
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
        (Some(text::NO_ADQL.into()), Some(text::BAD_LIMIT.into()))
    );
    assert_eq!(step(&mut opened), None, "nothing is sent");
    bounds(&mut opened, "adql-error");
    bounds(&mut opened, "limit-error");
}
