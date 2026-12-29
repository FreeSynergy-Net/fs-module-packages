#![cfg(unix)] // symbolic links of Unix: Windows port open

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Idle, NeverAsked, bytes, name, put, system};
use fs_core_os::{Native, OsRefusalKind};
use fs_core_value::Version;
use fs_module_packages_own_files::{ManifestStore, OwnFiles, RemoveError, RunningCheck, remove};

struct Busy;
impl RunningCheck for Busy {
    fn is_running(&self, _: &str) -> bool {
        true
    }
}

fn installed(tmp: &Path) -> PathBuf {
    let root = tmp.join("root");
    put(
        &root,
        "tasks",
        Version::new(1, 0, 0),
        &bytes(tmp, "one", "v1"),
    )
    .unwrap();
    root
}

#[test]
fn remove_takes_link_and_versions_away() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    remove(&root, "tasks", &Idle).unwrap();
    assert!(fs::symlink_metadata(root.join("current/tasks")).is_err());
    assert!(!root.join("packages/tasks").exists());
    assert_eq!(
        remove(&root, "tasks", &Idle),
        Err(RemoveError::NotInstalled)
    );
}

#[test]
fn a_running_program_is_not_removed_and_bad_names_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    assert_eq!(remove(&root, "tasks", &Busy), Err(RemoveError::Running));
    assert!(root.join("current/tasks/bin/prog").exists());
    assert_eq!(remove(&root, "../x", &Idle), Err(RemoveError::BadName));
}

#[test]
fn the_kind_removes_through_the_rules_and_forgets_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let tasks = name("tasks");
    let busy = Native::new(OwnFiles::new(&root, Box::new(Busy)).unwrap());
    let told = busy.remove(&tasks, &NeverAsked::default()).unwrap_err();
    assert_eq!(
        (told.kind(), told.detail()),
        (OsRefusalKind::Forbidden, "running")
    );
    let backend = system(&root);
    backend.remove(&tasks, &NeverAsked::default()).unwrap();
    assert_eq!(
        ManifestStore::new(&root).names().unwrap(),
        Vec::<String>::new()
    );
    // asked again: nothing is installed
    let told = backend.remove(&tasks, &NeverAsked::default()).unwrap_err();
    assert_eq!(told.kind(), OsRefusalKind::NotFound);
}
