#![cfg(unix)] // symbolic links of Unix: Windows port open
//! What the reader of `fs-format-targz` refuses reaches the install as a refusal that leaves the system as it was: the rows of the
//! install side (the rows of the reading itself are the reader's).

mod common;

use std::fs;
use std::path::Path;

use common::{bytes, put, tar_of};
use fs_module_packages_system::Version;

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);

fn active(root: &Path) -> String {
    fs::read_to_string(root.join("current/tasks/bin/prog")).unwrap()
}

/// The refused install leaves the active version, its folder and no temporary folder.
fn nothing_changed(root: &Path) {
    assert_eq!(active(root), "v1");
    let versions = fs::read_dir(root.join("packages/tasks")).unwrap();
    assert_eq!(versions.count(), 1, "no half-unpacked or second folder");
}

#[test]
fn a_path_named_twice_is_refused_and_leaves_the_previous_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let twice = tar_of(&[("bin/prog", "a"), ("bin/prog", "b")]);
    let told = put(&root, "tasks", V2, &twice).unwrap_err();
    assert!(told.contains("twice"), "{told}");
    nothing_changed(&root);
}

#[test]
fn a_path_below_a_file_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let below = tar_of(&[("bin", "a file"), ("bin/prog", "b")]);
    assert!(put(&root, "tasks", V2, &below).is_err());
    nothing_changed(&root);
}

#[test]
fn a_second_gzip_member_is_refused_and_nothing_of_it_is_unpacked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let mut two = tar_of(&[("bin/prog", "v2")]);
    two.extend(tar_of(&[("bin/hidden", "x")]));
    let told = put(&root, "tasks", V2, &two).unwrap_err();
    assert!(told.contains("left after the end"), "{told}");
    nothing_changed(&root);
}

#[test]
fn a_name_with_an_invisible_direction_mark_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let hostile = tar_of(&[("bin/pro\u{202e}g", "x")]);
    assert!(put(&root, "tasks", V2, &hostile).is_err());
    nothing_changed(&root);
}

#[test]
fn a_first_install_that_is_refused_leaves_no_folder_of_the_package() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let twice = tar_of(&[("a", "1"), ("a", "2")]);
    assert!(put(&root, "tasks", V1, &twice).is_err());
    assert!(!root.join("current/tasks").exists());
    let left = fs::read_dir(root.join("packages/tasks")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
    assert!(!root.join("manifests/tasks.toml").exists());
}
