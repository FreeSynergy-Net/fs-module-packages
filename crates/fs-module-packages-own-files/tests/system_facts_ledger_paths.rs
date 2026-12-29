#![cfg(unix)] // installs through the symbolic link of Unix: Windows port open
//! The list is a file of the person's own tree, so it is never trusted to name a place outside the package folder, and it is read only up
//! to a bound.

mod common;

use std::fs;
use std::path::Path;

use common::{Idle, bytes, name, put};
use fs_core_os::{OsRefusalKind, PackageSystem};
use fs_core_value::Version;
use fs_module_packages_own_files::{OwnFiles, Verdict, verify};

const BOUND: usize = 8 * 1024 * 1024;

fn kind(root: &Path) -> OwnFiles {
    OwnFiles::new(root, Box::new(Idle)).unwrap()
}

fn installed(tmp: &Path) -> std::path::PathBuf {
    let root = tmp.join("root");
    put(
        &root,
        "tasks",
        Version::new(1, 0, 0),
        &bytes(tmp, "a", "v1"),
    )
    .unwrap();
    root
}

fn list_path(root: &Path) -> std::path::PathBuf {
    root.join("manifests/tasks.toml")
}

fn with_path(root: &Path, path: &str) {
    let text = fs::read_to_string(list_path(root)).unwrap();
    assert!(text.contains("path = \"bin/prog\""));
    fs::write(
        list_path(root),
        text.replace("path = \"bin/prog\"", &format!("path = \"{path}\"")),
    )
    .unwrap();
}

const BAD: [&str; 6] = [
    "/home/person/.ssh/id_ed25519",
    "../outside",
    "./bin/prog",
    "bin/./prog",
    "./x/../../y",
    "bin//prog",
];

#[test]
fn a_path_of_the_list_that_leaves_the_folder_is_refused_as_a_damaged_ledger() {
    for bad in BAD {
        let tmp = tempfile::tempdir().unwrap();
        let root = installed(tmp.path());
        with_path(&root, bad);
        let object = kind(&root);
        let tasks = name("tasks");
        let files = object.files(&tasks).unwrap_err();
        assert_eq!(files.kind(), OsRefusalKind::CannotProve, "{bad}");
        assert_eq!(files.detail(), "ledger-damaged", "{bad}");
        let launch = object.launchable(&tasks).unwrap_err();
        assert_eq!(launch.kind(), OsRefusalKind::CannotProve, "{bad}");
    }
}

#[test]
fn the_check_of_the_files_never_reads_a_path_outside_the_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    with_path(&root, "/etc/hostname");
    let reports = verify(&root, Some("tasks"), &|_| String::new()).unwrap();
    assert_eq!(reports[0].files[0].1, Verdict::Unreadable);
}

#[test]
fn a_list_over_the_bound_is_refused_and_one_at_the_bound_is_read() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let text = fs::read_to_string(list_path(&root)).unwrap();
    let pad = |total: usize| format!("{text}#{}\n", "x".repeat(total - text.len() - 2));
    fs::write(list_path(&root), pad(BOUND)).unwrap();
    assert_eq!(fs::metadata(list_path(&root)).unwrap().len(), BOUND as u64);
    let object = kind(&root);
    assert!(object.files(&name("tasks")).is_ok());
    fs::write(list_path(&root), pad(BOUND + 1)).unwrap();
    let refused = object.files(&name("tasks")).unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::CannotProve);
    assert_eq!(refused.detail(), "ledger-damaged");
}
