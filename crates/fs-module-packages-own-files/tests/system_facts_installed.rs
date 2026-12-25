#![cfg(unix)] // installs through the symbolic link of Unix: Windows port open
//! What the kind says about an installed package: nothing where it has no record, no kept version before a second install (fail
//! closed defaults).

mod common;

use common::{Idle, name, put};
use fs_module_packages_own_files::OwnFiles;
use fs_module_packages_system::{Origin, OsRefusalKind, PackageSystem, Version};

fn kind(root: &std::path::Path) -> OwnFiles {
    OwnFiles::new(root, Box::new(Idle)).unwrap()
}

#[test]
fn it_says_nothing_where_it_has_no_record() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(
        &root,
        "tasks",
        Version::new(1, 0, 0),
        &common::bytes(tmp.path(), "a", "v1"),
    )
    .unwrap();
    let object = kind(&root);
    let tasks = name("tasks");
    assert_eq!(object.origin(&tasks).unwrap(), Origin::Unknown);
    assert!(object.launchable(&tasks).unwrap().is_none());
    assert_eq!(
        object.files(&tasks).unwrap_err().kind(),
        OsRefusalKind::Unsupported
    );
    assert_eq!(object.kept(&tasks).unwrap(), Vec::<Version>::new());
}

#[test]
fn a_kept_version_is_none_before_a_second_install() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(
        &root,
        "tasks",
        Version::new(1, 0, 0),
        &common::bytes(tmp.path(), "a", "v1"),
    )
    .unwrap();
    assert_eq!(
        kind(&root).kept(&name("tasks")).unwrap(),
        Vec::<Version>::new()
    );
}
