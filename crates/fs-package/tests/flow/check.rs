//! What the check refuses: other bytes, other kinds, a proof about something else.

use fs_kernel_catalogs::registry::Registry;
use fs_kernel_signing::{CheckedName, Digest, Purpose, SignatureKind, Stage, VerifyError};
use fs_package::Shelf;

use crate::common::{gates, machine};
use crate::fakes::Check;
use crate::setup::{BYTES, FILE, Setup, artifact, empty, offered};

#[test]
fn other_bytes_and_other_kinds_are_refused() {
    let setup = Setup::new();
    setup.page(FILE, b"The Package");
    assert_eq!(setup.stop(&offered(artifact())), "digest-mismatch");

    let mut setup = Setup::new();
    setup.verifiers = Registry::new();
    assert_eq!(setup.stop(&offered(artifact())), "signature-kind-unknown");
}

#[test]
fn bytes_changed_after_the_verifier_looked_are_never_staged() {
    for other in [&b"The Package"[..], b"the package and more"] {
        let check = Check {
            then: Some(other),
            ..Check::default()
        };
        let seen = check.seen.clone();
        let setup = Setup::with(check);
        assert_eq!(setup.stop(&offered(artifact())), "digest-mismatch");
        assert!(!seen.lock().unwrap().as_ref().unwrap().exists());
    }
}

#[test]
fn a_proof_about_something_else_stages_nothing() {
    // Other bytes of the same size, put in place and vouched for: they match their own proof, not the admission.
    let other_bytes = Check {
        then: Some(b"The Package"),
        vouch_then: true,
        ..Check::default()
    };
    let other_kind = Check {
        vouch_as: Some(SignatureKind::AUTHENTICODE),
        ..Check::default()
    };
    for check in [other_bytes, other_kind] {
        let setup = Setup::with(check);
        let (offer, gates, machine) = (offered(artifact()), gates(), machine());
        let shelf = Shelf::default();
        let admitted = gates.judge(&offer, &machine).unwrap();
        let stop = setup
            .downloader()
            .download(admitted, &setup.person)
            .and_then(|d| d.check(&setup.verifiers, &setup.person))
            .and_then(|c| c.confirm(&offer, &gates, &machine, &shelf))
            .unwrap_err();
        assert_eq!(stop.code(), "check-failed");
        assert!(shelf.staged(&Digest::of(BYTES)).is_none());
        assert!(shelf.staged(&Digest::of(b"The Package")).is_none());
        assert!(empty(setup.folder.path()));
    }
}

#[test]
fn a_signature_without_the_purpose_of_a_package_is_its_own_refusal() {
    let of = |name| Purpose::parse(name).unwrap();
    let expected = of("package");
    for no in [
        VerifyError::WrongPurpose {
            expected: expected.clone(),
            found: None,
        },
        VerifyError::WrongPurpose {
            expected: expected.clone(),
            found: Some(of("catalog")),
        },
        VerifyError::SeveralPurposes {
            expected: expected.clone(),
            first: of("catalog"),
        },
    ] {
        let setup = Setup::with(Check {
            refuse: Some(no),
            ..Check::default()
        });
        assert_eq!(setup.stop(&offered(artifact())), "signature-purpose");
        assert!(empty(setup.folder.path()));
    }
}
