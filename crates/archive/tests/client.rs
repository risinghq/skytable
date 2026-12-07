use std::net::TcpListener;
use std::path::Path;

use skytable_archive::fake::{self, Archive};
use skytable_archive::{Cancel, Client, Error, Fetched, Phase, Progress, Query, Received};
use skytable_core::fits;

const ADQL: &str = "SELECT TOP 5 source_id, ra, dec, phot_g_mean_mag, bp_rp, parallax \
                    FROM gaiadr3.gaia_source WHERE random_index < 1000 ORDER BY random_index";

#[derive(Debug)]
enum Expect {
    Fetched(Fetched),
    Query(&'static str),
    Status(u16),
    Aborted,
    Stalled(Phase),
    Network,
    Protocol(&'static str),
    Cancelled,
}

impl Expect {
    fn matches(&self, outcome: &Result<Fetched, Error>) -> bool {
        match (self, outcome) {
            (Expect::Fetched(want), Ok(got)) => want == got,
            (Expect::Query(part), Err(Error::Query { message })) => message.contains(part),
            (Expect::Status(want), Err(Error::Status { status })) => want == status,
            (Expect::Aborted, Err(Error::Aborted)) => true,
            (Expect::Stalled(want), Err(Error::Stalled { phase })) => want == phase,
            (Expect::Network, Err(Error::Network(_))) => true,
            (Expect::Protocol(part), Err(Error::Protocol(message))) => message.contains(part),
            (Expect::Cancelled, Err(Error::Cancelled)) => true,
            _ => false,
        }
    }
}

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("a readable directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();

    names
}

fn assert_outcome(name: &str, outcome: &Result<Fetched, Error>, expect: &Expect, directory: &Path) {
    assert!(
        expect.matches(outcome),
        "{name}: got {outcome:?}, want {expect:?}"
    );

    match outcome {
        Ok(fetched) => {
            assert_eq!(files(directory), ["result.fits"], "{name}: files");

            let table = fits::read_path(&directory.join("result.fits"))
                .expect("a readable table")
                .table;
            assert_eq!(
                table.rows() as u64,
                fetched.rows,
                "{name}: rows skytable reads"
            );
        }
        Err(_) => assert!(
            files(directory).is_empty(),
            "{name}: left {:?}",
            files(directory)
        ),
    }
}

struct Case {
    name: &'static str,
    limit: u64,
    archive: fn(&mut Archive, u64),
    expect: Expect,
    deleted: bool,
}

#[test]
fn run_saves_the_result_or_reports_why_not() {
    let cases = [
        Case {
            name: "completes under the row limit",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["QUEUED", "EXECUTING", "COMPLETED"]);
                archive.serves("/results/result", 200, "application/fits", fake::RESULT);
            },
            expect: Expect::Fetched(Fetched {
                rows: fake::RESULT_ROWS,
                truncated: false,
            }),
            deleted: true,
        },
        Case {
            name: "stops at the row limit",
            limit: fake::RESULT_ROWS,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["COMPLETED"]);
                archive.serves("/results/result", 200, "application/fits", fake::RESULT);
            },
            expect: Expect::Fetched(Fetched {
                rows: fake::RESULT_ROWS,
                truncated: true,
            }),
            deleted: true,
        },
        Case {
            name: "fails on the archive with an error summary",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["EXECUTING", "ERROR"]);
                archive.serves("", 200, "text/xml", fake::JOB_ERROR.as_bytes());
            },
            expect: Expect::Query("1 unresolved identifiers: nosuchcol"),
            deleted: true,
        },
        Case {
            name: "fails on the archive with only an error document",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["ERROR"]);
                archive.serves("", 404, "text/html", b"<html></html>");
                archive.serves("/error", 200, "application/xml", fake::ERROR.as_bytes());
            },
            expect: Expect::Query("Unknown column \"nosuchcol\""),
            deleted: true,
        },
        Case {
            name: "rejects the request with an error document",
            limit: 10,
            archive: |archive, _| archive.rejects(400, "application/xml", fake::REJECTED),
            expect: Expect::Query("Encountered \" <REGULAR_IDENTIFIER> \"SELEC \"\""),
            deleted: false,
        },
        Case {
            name: "is overloaded",
            limit: 10,
            archive: |archive, _| archive.rejects(503, "text/html", fake::OVERLOADED),
            expect: Expect::Status(503),
            deleted: false,
        },
        Case {
            name: "aborts the job",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["ABORTED"]);
            },
            expect: Expect::Aborted,
            deleted: true,
        },
        Case {
            name: "loses the job",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["EXECUTING", "UNKNOWN", "polled again"]);
            },
            expect: Expect::Stalled(Phase::Unknown),
            deleted: true,
        },
        Case {
            name: "holds the job",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["HELD", "polled again"]);
            },
            expect: Expect::Stalled(Phase::Held),
            deleted: true,
        },
        Case {
            name: "leaves the job pending",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["PENDING", "polled again"]);
            },
            expect: Expect::Stalled(Phase::Pending),
            deleted: true,
        },
        Case {
            name: "breaks off the download",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["COMPLETED"]);
                archive.breaks("/results/result", "application/fits", &fake::RESULT[..2880]);
            },
            expect: Expect::Network,
            deleted: true,
        },
        Case {
            name: "is overloaded while reporting a failed job",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["ERROR"]);
                archive.serves("", 503, "text/html", fake::OVERLOADED.as_bytes());
                archive.serves("/error", 503, "text/html", fake::OVERLOADED.as_bytes());
            },
            expect: Expect::Status(503),
            deleted: true,
        },
        Case {
            name: "breaks off the reports of a failed job",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["ERROR"]);
                archive.breaks("", "text/xml", &fake::JOB_ERROR.as_bytes()[..1024]);
                archive.breaks("/error", "application/xml", &fake::ERROR.as_bytes()[..128]);
            },
            expect: Expect::Network,
            deleted: true,
        },
        Case {
            name: "sends a result without its last 2880-byte block",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["COMPLETED"]);
                archive.serves(
                    "/results/result",
                    200,
                    "application/fits",
                    &fake::RESULT[..fake::RESULT.len() - 2880],
                );
            },
            expect: Expect::Protocol("cut off"),
            deleted: true,
        },
        Case {
            name: "sends a result without the padding of its last block",
            limit: 10,
            archive: |archive, limit| {
                archive.accepts(ADQL, limit);
                archive.phases(&["COMPLETED"]);
                archive.serves(
                    "/results/result",
                    200,
                    "application/fits",
                    &fake::RESULT[..fake::RESULT.len() - 2880 + 40 * fake::RESULT_ROWS as usize],
                );
            },
            expect: Expect::Protocol("cut off"),
            deleted: true,
        },
    ];

    for case in cases {
        let mut archive = Archive::start();
        (case.archive)(&mut archive, case.limit);
        let delete = archive.deletes();

        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("result.fits");
        let query = Query::new(ADQL, case.limit);
        let outcome = archive
            .client()
            .run(&query, &path, &Cancel::new(), &Progress::new());

        assert_outcome(case.name, &outcome, &case.expect, directory.path());
        assert_eq!(delete.matched(), case.deleted, "{}: job deleted", case.name);
    }
}

#[test]
fn progress_counts_the_rows_received_once_the_table_header_arrives() {
    struct Case {
        name: &'static str,
        sent: &'static [u8],
        broken: bool,
        received: Option<Received>,
    }

    let cases = [
        Case {
            name: "the whole result",
            sent: fake::RESULT,
            broken: false,
            received: Some(Received {
                rows: fake::RESULT_ROWS,
                total: fake::RESULT_ROWS,
            }),
        },
        Case {
            name: "a download broken after two rows",
            sent: &fake::RESULT[..fake::RESULT_DATA + 2 * fake::RESULT_ROW_BYTES + 10],
            broken: true,
            received: Some(Received {
                rows: 2,
                total: fake::RESULT_ROWS,
            }),
        },
        Case {
            name: "a download broken before the table header",
            sent: &fake::RESULT[..2880],
            broken: true,
            received: None,
        },
    ];

    for case in cases {
        let mut archive = Archive::start();
        archive.accepts(ADQL, 10);
        archive.phases(&["COMPLETED"]);
        if case.broken {
            archive.breaks("/results/result", "application/fits", case.sent);
        } else {
            archive.serves("/results/result", 200, "application/fits", case.sent);
        }
        archive.deletes();

        let directory = tempfile::tempdir().expect("a temporary directory");
        let progress = Progress::new();
        let _ = archive.client().run(
            &Query::new(ADQL, 10),
            &directory.path().join("result.fits"),
            &Cancel::new(),
            &progress,
        );

        assert_eq!(progress.received(), case.received, "{}", case.name);
    }
}

#[test]
fn cancel_stops_the_query_and_deletes_the_job() {
    let mut cancelling_phase = Archive::start();
    cancelling_phase.accepts(ADQL, 10);
    let cancel_in_phase = Cancel::new();
    let cancel = cancel_in_phase.clone();
    cancelling_phase
        .server
        .mock("GET", fake::job("/phase").as_str())
        .with_body_from_request(move |_| {
            cancel.cancel();
            b"EXECUTING".to_vec()
        })
        .create();

    let mut cancelling_download = Archive::start();
    cancelling_download.accepts(ADQL, 10);
    cancelling_download.phases(&["COMPLETED"]);
    let cancel_in_download = Cancel::new();
    let cancel = cancel_in_download.clone();
    cancelling_download
        .server
        .mock("GET", fake::job("/results/result").as_str())
        .with_chunked_body(move |body| {
            body.write_all(&fake::RESULT[..2880])?;
            cancel.cancel();
            body.write_all(&fake::RESULT[2880..])
        })
        .create();

    let cases = [
        ("while the job runs", cancelling_phase, cancel_in_phase),
        (
            "while the result downloads",
            cancelling_download,
            cancel_in_download,
        ),
    ];

    for (name, mut archive, cancel) in cases {
        let delete = archive.deletes();

        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("result.fits");
        let outcome = archive
            .client()
            .run(&Query::new(ADQL, 10), &path, &cancel, &Progress::new());

        assert_outcome(name, &outcome, &Expect::Cancelled, directory.path());
        assert!(delete.matched(), "{name}: job deleted");
    }
}

#[test]
fn a_closed_connection_is_a_network_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let address = listener.local_addr().expect("a bound address");
    let closer = std::thread::spawn(move || {
        let (connection, _) = listener.accept().expect("a connection");
        drop(connection);
    });

    let client = Client::new(&format!("http://{address}/tap")).expect("a valid URL");
    let outcome = client.submit(&Query::new(ADQL, 10));

    closer.join().expect("the closer thread");
    assert!(matches!(outcome, Err(Error::Network(_))), "got {outcome:?}");
}

#[test]
fn abort_asks_the_archive_to_stop_the_job() {
    let mut archive = Archive::start();
    archive.accepts(ADQL, 10);
    let abort = archive
        .server
        .mock("POST", fake::job("/phase").as_str())
        .match_body(mockito::Matcher::UrlEncoded("PHASE".into(), "ABORT".into()))
        .with_status(303)
        .with_header("location", &format!("{}/phase", archive.job_url()))
        .create();
    archive.phases(&["ABORTED"]);

    let client = archive.client();
    let job = client.submit(&Query::new(ADQL, 10)).expect("a job");
    assert_eq!(job.url(), archive.job_url());

    client.abort(&job).expect("an abort");
    abort.assert();
    assert_eq!(client.phase(&job).expect("a phase"), Phase::Aborted);
}
