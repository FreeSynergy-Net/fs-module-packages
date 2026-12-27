//! Rows of the guards in front of the helper and of its small adapters: who the person is, the audit file, the user change.
//!
//! Pattern: Table of cases - every guard is a row with the input it must refuse.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use fs_module_packages_helper::{
    Audit as _, LogFile, PersonStore, PlanStore as _, as_person, person_gid, person_of,
};

#[test]
fn the_person_is_one_number_that_is_not_root() {
    assert_eq!(person_of(Some("1000")), Some(1000));
    assert_eq!(person_of(Some("999")), None);
    assert_eq!(person_of(Some("4294967294")), Some(4_294_967_294));
    for bad in [
        None,
        Some(""),
        Some("0"),
        Some("1"),
        Some("500"),
        Some("00"),
        Some("-1"),
        Some("1000 "),
        Some(" 1000"),
        Some("1e3"),
        Some("0x10"),
        Some("1000;id"),
        Some("4294967296"),
        Some("root"),
    ] {
        assert_eq!(person_of(bad), None, "{bad:?}");
    }
}

#[test]
fn the_audit_file_is_made_private_appended_to_and_free_of_control_characters() {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a folder");
    let path = folder.path().join("audit.log");
    let log = LogFile::at(path.clone());
    log.note("first");
    log.note("second\nforged line\u{1b}[31m");
    let text = fs::read_to_string(&path).expect("the log");
    assert_eq!(text, "first\nsecondforged line[31m\n");
    assert_eq!(
        fs::metadata(&path).expect("facts").permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn the_audit_file_is_never_opened_through_a_link() {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a folder");
    let target = folder.path().join("elsewhere");
    fs::write(&target, "kept").expect("a target");
    let link = folder.path().join("audit.log");
    std::os::unix::fs::symlink(&target, &link).expect("a link");
    LogFile::at(link).note("must not land");
    assert_eq!(fs::read_to_string(&target).expect("the target"), "kept");
}

#[test]
fn a_process_that_is_not_root_cannot_become_the_person_and_reads_nothing() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let ran = as_person(1000, 1000, || "the work ran");
    assert_eq!(ran, None);
    let store = PersonStore::new(1000, 1000, std::path::PathBuf::from("/nonexistent/plans"));
    let id = fs_core_os::PlanId::from_hex(
        "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff",
    )
    .expect("an id");
    assert!(store.plan_files(id).is_err());
}

#[test]
fn a_guarded_log_in_a_folder_that_is_not_roots_writes_nothing() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a folder");
    let path = folder.path().join("audit.log");
    LogFile::guarded(path.clone()).note("must not land");
    assert!(!path.exists());
}

#[test]
fn the_group_of_a_person_comes_from_the_runtime_folder_of_exactly_that_user_or_not_at_all() {
    // a user id that has no runtime folder, and one far above any account: no group, so nothing is read
    assert_eq!(person_gid(4_000_000_000), None);
    assert_eq!(person_gid(999_999), None);
}
