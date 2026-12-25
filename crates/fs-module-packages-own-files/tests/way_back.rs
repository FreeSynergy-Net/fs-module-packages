#![cfg(unix)] // symbolic links of Unix: Windows port open
//! The way back: only to what the last switch replaced, only once, with its own list, and never to a tree that changed.

use std::fs;
use std::path::Path;

mod common;

use common::{bytes, name, proof, put, restore, system};
use fs_module_packages_own_files::{Basis, ManifestStore};
use fs_module_packages_system::{OsRefusalKind, Version};

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);
const V3: Version = Version::new(1, 2, 0);
const NOT_REPLACED: &str = "version-not-kept";

fn active(root: &Path) -> String {
    fs::read_to_string(root.join("current/tasks/bin/prog")).unwrap()
}

#[test]
fn the_way_back_puts_the_previous_version_and_its_own_list_back() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let first = ManifestStore::new(&root).load("tasks").unwrap().unwrap();
    assert_eq!(
        (first.basis, first.signer.as_str()),
        // the signer of the fake stage: the fingerprint of every proof it hands out
        (Basis::Installed, proof(b"").fingerprint().as_str())
    );
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    assert_eq!(
        restore(&root, "tasks", Some(Version::new(9, 0, 0))),
        Err(NOT_REPLACED.into())
    );
    assert_eq!(active(&root), "v2");
    restore(&root, "tasks", Some(V1)).unwrap();
    assert_eq!(active(&root), "v1");
    assert_eq!(
        ManifestStore::new(&root).load("tasks").unwrap(),
        Some(first)
    );
}

#[test]
fn the_way_back_goes_only_to_what_was_replaced_and_only_once() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    for (v, text) in [(V1, "v1"), (V2, "v2"), (V3, "v3")] {
        put(&root, "tasks", v, &bytes(tmp.path(), text, text)).unwrap();
    }
    // only the version the last switch replaced is kept for a way back
    assert_eq!(restore(&root, "tasks", Some(V1)), Err(NOT_REPLACED.into()));
    assert_eq!(active(&root), "v3");
    restore(&root, "tasks", Some(V2)).unwrap();
    assert_eq!(active(&root), "v2");
    // used up: no second step back
    assert_eq!(restore(&root, "tasks", Some(V1)), Err(NOT_REPLACED.into()));
    assert_eq!(active(&root), "v2");
}

#[test]
fn a_kept_version_that_changed_is_never_activated() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    // someone changed the kept tree after it was proved and listed
    fs::write(root.join("packages/tasks/1.0.0/bin/prog"), "evil").unwrap();
    assert_eq!(
        restore(&root, "tasks", Some(V1)),
        Err("kept-version-changed".into())
    );
    assert_eq!(active(&root), "v2");
}

#[test]
fn a_damaged_ledger_refuses_and_never_guesses() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    fs::write(root.join("replaced/tasks"), "../../etc").unwrap();
    let object = system(&root);
    let told = object.kept(&name("tasks")).unwrap_err();
    assert_eq!(told.kind(), OsRefusalKind::CannotProve);
    assert_eq!(
        restore(&root, "tasks", Some(V1)),
        Err("ledger-damaged".into())
    );
    assert_eq!(active(&root), "v2");
}

#[test]
fn a_fact_that_cannot_be_read_at_all_is_a_damaged_ledger_and_never_a_guess() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    // the fact is a folder: it exists, but reading it fails with something other than "not found"
    fs::remove_file(root.join("replaced/tasks")).unwrap();
    fs::create_dir(root.join("replaced/tasks")).unwrap();
    let told = system(&root).kept(&name("tasks")).unwrap_err();
    assert_eq!(told.kind(), OsRefusalKind::CannotProve);
    assert_eq!(told.detail(), "ledger-damaged");
}
