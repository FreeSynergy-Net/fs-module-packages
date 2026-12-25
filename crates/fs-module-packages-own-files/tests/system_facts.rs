//! The facts of the kind that the contract asks: its name, that it never hands a file to a package manager, that no manager is at
//! work, and that it says nothing where it has no record (fail closed defaults).

mod common;

use common::{Idle, name, put, staged};
use fs_kernel_types::contract_name::CheckedName as _;
use fs_module_packages_own_files::{NAME, OwnFiles};
use fs_module_packages_system::{
    Order, Origin, OsRefusalKind, PackageSystem, PackageWork, Version,
};

fn kind(root: &std::path::Path) -> OwnFiles {
    OwnFiles::new(root, Box::new(Idle)).unwrap()
}

#[test]
fn the_name_is_own_files_and_a_valid_name_of_the_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let object = kind(tmp.path());
    assert_eq!(NAME, "own-files");
    assert_eq!(object.name().as_str(), "own-files");
}

#[test]
fn nothing_is_handed_to_a_package_manager_and_no_manager_is_at_work() {
    let tmp = tempfile::tempdir().unwrap();
    let object = kind(tmp.path());
    let tasks = name("tasks");
    let told = object.prepare(&tasks, b"bytes").err().unwrap();
    assert_eq!(told.kind(), OsRefusalKind::Unsupported);
    assert!(object.at_work().settled() && object.at_work() == PackageWork::Idle);
    let stage = staged(b"anything");
    assert!(
        object
            .look(&Order::new(&tasks, Version::new(1, 0, 0), &stage, ""))
            .is_ok()
    );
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
