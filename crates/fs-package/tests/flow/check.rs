//! What the check refuses: other bytes, other kinds, an answer about something else; and what the operator is asked.

use fs_package::{Shelf, SignatureChecks};

use crate::common::{gates, machine};
use crate::fakes::Check;
use crate::setup::{BYTES, FILE, Setup, artifact, digest_of, empty, offered};

#[test]
fn other_bytes_and_other_kinds_are_refused() {
    let check = Check::default();
    let seen = check.seen.clone();
    let setup = Setup::with(check);
    setup.page(FILE, b"The Package");
    assert_eq!(setup.stop(&offered(artifact())), "digest-mismatch");
    assert!(
        seen.lock().unwrap().is_none(),
        "the operator is not asked about other bytes"
    );

    let mut setup = Setup::new();
    setup.checks = SignatureChecks::new();
    assert_eq!(setup.stop(&offered(artifact())), "signature-kind-unknown");
}

#[test]
fn the_operator_is_asked_about_the_measured_bytes_with_the_keys_the_time_and_the_purpose() {
    let check = Check::default();
    let seen = check.seen.clone();
    let setup = Setup::with(check);
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let admitted = gates.judge(&offer, &machine).unwrap();
    let checked = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.trust(), &setup.person));
    assert!(checked.is_ok());
    let claim = seen.lock().unwrap().clone().unwrap();
    assert_eq!(claim.data, BYTES);
    assert_eq!(claim.signature.as_deref(), Some(&b"good"[..]));
    assert_eq!(claim.keys, setup.keys.armored());
    assert_eq!(claim.at, setup.trust().at);
    assert_eq!(claim.purpose.as_deref(), Some("package"));
}

#[test]
fn an_answer_about_something_else_stages_nothing() {
    let setup = Setup::with(Check {
        answer_as: Some("authenticode"),
        ..Check::default()
    });
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let shelf = Shelf::default();
    let admitted = gates.judge(&offer, &machine).unwrap();
    let stop = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.trust(), &setup.person))
        .and_then(|c| c.confirm(&offer, &gates, &machine, &shelf))
        .unwrap_err();
    assert_eq!(stop.code(), "check-failed");
    assert!(shelf.staged(&digest_of(BYTES)).is_none());
    assert!(empty(setup.folder.path()));
}

#[test]
fn every_no_of_the_operator_has_its_reason() {
    for (code, reason) in [
        ("signature-missing", "signature-missing"),
        ("signature-invalid", "signature-invalid"),
        ("key-unknown", "signature-unknown-key"),
        ("purpose-mismatch", "signature-purpose"),
        ("claim-too-large", "signature-too-large"),
        ("key-expired", "check-failed"),
        ("signature-expired", "check-failed"),
        ("key-revoked", "check-failed"),
        ("weak-algorithm", "check-failed"),
    ] {
        let setup = Setup::with(Check {
            refuse: Some(code),
            ..Check::default()
        });
        assert_eq!(setup.stop(&offered(artifact())), reason, "{code}");
        assert!(empty(setup.folder.path()));
    }
}

#[test]
fn a_yes_for_a_key_that_is_not_trusted_stages_nothing() {
    let setup = Setup::with(Check {
        says: Some("CD34".repeat(10)),
        ..Check::default()
    });
    assert_eq!(setup.stop(&offered(artifact())), "signature-unknown-key");
}
