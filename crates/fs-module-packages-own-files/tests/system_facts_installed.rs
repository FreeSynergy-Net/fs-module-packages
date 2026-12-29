#![cfg(unix)] // installs through the symbolic link of Unix: Windows port open
//! What the kind says about an installed package: the answers of the record, and no kept version before a second install.

mod common;

use common::{Idle, name, put};
use fs_core_os::{Origin, PackageSystem};
use fs_core_value::Version;
use fs_module_packages_own_files::OwnFiles;

fn kind(root: &std::path::Path) -> OwnFiles {
    OwnFiles::new(root, Box::new(Idle)).unwrap()
}

#[test]
fn the_files_the_origin_and_the_launch_are_answered_from_the_record_and_nothing_is_kept_before_a_second_install()
 {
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
    assert_ne!(object.origin(&tasks).unwrap(), Origin::Unknown);
    assert!(object.launchable(&tasks).unwrap().is_some());
    assert_eq!(object.files(&tasks).unwrap().paths().len(), 1);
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
