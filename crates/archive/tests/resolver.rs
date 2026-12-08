use skytable_archive::fake::{self, Archive};
use skytable_archive::{Error, Position};

#[test]
fn a_known_name_gives_its_position() {
    let mut archive = Archive::start();
    archive.knows("sigma%20Ori", fake::SESAME_FOUND);

    let position = archive
        .resolver()
        .resolve("  sigma Ori ")
        .expect("an answer");

    assert_eq!(
        position,
        Some(Position {
            ra: 84.68652243,
            dec: -2.60007866
        })
    );
}

#[test]
fn an_unknown_name_gives_none() {
    let mut archive = Archive::start();
    archive.knows("zzzznotanobject", fake::SESAME_UNKNOWN);

    let position = archive
        .resolver()
        .resolve("zzzznotanobject")
        .expect("an answer");

    assert_eq!(position, None);
}

#[test]
fn a_failing_service_is_an_error() {
    let mut archive = Archive::start();
    archive
        .server
        .mock("GET", "/sesame")
        .match_query(mockito::Matcher::Any)
        .with_status(503)
        .create();

    let error = archive.resolver().resolve("M4").expect_err("a failure");

    assert!(matches!(error, Error::Status { status: 503 }), "{error:?}");
}
