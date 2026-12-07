//! Mirrors, limits, addresses and the stop of the person.

use fs_kernel_catalogs::software::MirrorState;
use fs_package::Machine;

use crate::common::{gates, machine};
use crate::setup::{BYTES, FILE, SIGNATURE, Setup, artifact, mirror, offered};

#[test]
fn without_a_live_mirror_nothing_is_asked_for() {
    for mirrors in [
        Vec::new(),
        vec![mirror(FILE, MirrorState::Pending)],
        vec![mirror(FILE, MirrorState::Rejected)],
        vec![mirror("", MirrorState::Live)],
        vec![mirror("/etc/passwd", MirrorState::Live)],
        vec![mirror("fake://", MirrorState::Live)],
        vec![mirror("ftp://one/file", MirrorState::Live)],
    ] {
        let setup = Setup::new();
        let mut artifact = artifact();
        artifact.mirrors = mirrors;
        assert_eq!(setup.stop(&offered(artifact)), "no-mirror");
        assert_eq!(setup.asked(), Vec::<String>::new());
    }
}

#[test]
fn a_detached_signature_without_a_usable_address_ends_closed() {
    let setup = Setup::new();
    let mut without = artifact();
    without.signature = without.signature.map(|mut s| {
        s.url = None;
        s
    });
    assert_eq!(setup.stop(&offered(without)), "signature-missing");

    let mut nowhere = artifact();
    nowhere.signature = nowhere.signature.map(|mut s| {
        s.url = Some("f.asc".to_owned());
        s
    });
    assert_eq!(setup.stop(&offered(nowhere)), "signature-unfetched");
}

#[test]
fn a_file_for_any_machine_is_closed_unless_the_machine_names_it() {
    let mut anywhere = artifact();
    anywhere.cell.target = fs_kernel_catalogs::software::TargetId::parse("any+any+rpm").unwrap();
    let offer = offered(anywhere);
    let refused = gates().judge(&offer, &machine()).unwrap_err();
    assert_eq!(refused.all()[0].reason.code(), "no-file-for-this-machine");

    // Named by the machine it takes the same way and the same checks.
    let setup = Setup::new();
    setup.page(SIGNATURE, b"forged");
    let any = Machine::new(vec![offer.releases[0].artifacts[0].cell.target.clone()]);
    let admitted = gates().judge(&offer, &any).unwrap();
    let stop = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.verifiers, &setup.person))
        .unwrap_err();
    assert_eq!(stop.code(), "signature-invalid");
}

#[test]
fn limits_hold_before_and_while_reading() {
    let mut setup = Setup::new();
    setup.limits.file = BYTES.len() as u64 - 1;
    assert_eq!(setup.stop(&offered(artifact())), "too-large");
    assert_eq!(setup.asked(), Vec::<String>::new());

    let setup = Setup::new();
    setup.page(FILE, b"the package and much more");
    assert_eq!(setup.stop(&offered(artifact())), "fetch-failed");
    setup.page(FILE, b"short");
    assert_eq!(setup.stop(&offered(artifact())), "size-mismatch");

    let mut setup = Setup::new();
    setup.limits.signature = 3;
    assert_eq!(setup.stop(&offered(artifact())), "signature-unfetched");
}

#[test]
fn a_failing_mirror_gives_way_to_the_next() {
    let setup = Setup::new();
    let mut two = artifact();
    two.mirrors
        .insert(0, mirror("fake://gone", MirrorState::Live));
    let offer = offered(two);
    let admitted = gates().judge(&offer, &machine()).unwrap();
    let downloaded = setup.downloader().download(admitted, &setup.person);
    assert!(downloaded.is_ok());
    assert_eq!(setup.asked(), ["fake://gone", FILE, SIGNATURE]);
}

#[test]
fn a_stop_of_the_person_ends_the_download() {
    let mut setup = Setup::new();
    setup.person.stop_at_progress = true;
    assert_eq!(setup.stop(&offered(artifact())), "cancelled");
    assert_eq!(setup.asked(), [FILE]);
}
