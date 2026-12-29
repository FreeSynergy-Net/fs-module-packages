#![cfg(unix)] // modes, owners and links of Unix: Windows answers no launch (port open)
//! The program a package offers to start: one regular file of the package's own versioned folder, owned by the person, not writable by
//! group or others, not a link.

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use common::{Idle, name, put, tar_of};
use fs_core_os::PackageSystem;
use fs_core_value::Version;
use fs_module_packages_own_files::OwnFiles;

const V1: Version = Version::new(1, 0, 0);

fn launch_of(root: &Path) -> Option<PathBuf> {
    let object = OwnFiles::new(root, Box::new(Idle)).unwrap();
    object
        .launchable(&name("tasks"))
        .unwrap()
        .map(|l| l.path().to_owned())
}

fn installed(tmp: &Path, files: &[(&str, &str)]) -> PathBuf {
    let root = tmp.join("root");
    put(&root, "tasks", V1, &tar_of(files)).unwrap();
    root
}

fn folder(root: &Path) -> PathBuf {
    std::path::absolute(root)
        .unwrap()
        .join("packages/tasks/1.0.0")
}

#[test]
fn the_one_runnable_program_in_bin_is_offered() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "x"), ("share/doc", "d")]);
    assert_eq!(launch_of(&root), Some(folder(&root).join("bin/prog")));
}

#[test]
fn of_two_programs_the_one_named_like_the_package_is_offered_and_without_it_none() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/other", "x"), ("bin/tasks", "y")]);
    assert_eq!(launch_of(&root), Some(folder(&root).join("bin/tasks")));
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/one", "x"), ("bin/two", "y")]);
    assert_eq!(launch_of(&root), None);
}

#[test]
fn two_versions_offer_the_program_of_the_active_one() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "v1")]);
    put(
        &root,
        "tasks",
        Version::new(1, 1, 0),
        &tar_of(&[("bin/tasks", "v2")]),
    )
    .unwrap();
    assert_eq!(
        launch_of(&root),
        Some(folder(&root).with_file_name("1.1.0").join("bin/tasks"))
    );
}

#[test]
fn a_link_in_place_of_the_program_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "x")]);
    let elsewhere = tmp.path().join("elsewhere");
    fs::write(&elsewhere, "y").unwrap();
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o755)).unwrap();
    let prog = folder(&root).join("bin/prog");
    fs::remove_file(&prog).unwrap();
    symlink(&elsewhere, &prog).unwrap();
    assert_eq!(launch_of(&root), None);
}

#[test]
fn a_program_that_group_or_others_may_write_is_refused() {
    for mode in [0o757, 0o775] {
        let tmp = tempfile::tempdir().unwrap();
        let root = installed(tmp.path(), &[("bin/prog", "x")]);
        let prog = folder(&root).join("bin/prog");
        fs::set_permissions(&prog, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(launch_of(&root), None, "mode {mode:o}");
    }
}

#[test]
fn a_file_that_is_not_runnable_by_its_owner_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "x")]);
    fs::set_permissions(
        folder(&root).join("bin/prog"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    assert_eq!(launch_of(&root), None);
}

#[test]
fn a_file_that_leaves_the_versioned_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "x")]);
    let outside = tmp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("prog"), "y").unwrap();
    fs::set_permissions(outside.join("prog"), fs::Permissions::from_mode(0o755)).unwrap();
    let bin = folder(&root).join("bin");
    fs::remove_dir_all(&bin).unwrap();
    symlink(&outside, &bin).unwrap();
    assert_eq!(launch_of(&root), None);
}

#[test]
fn a_versioned_folder_that_is_a_link_to_elsewhere_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path(), &[("bin/prog", "x")]);
    let moved = tmp.path().join("moved");
    let version = folder(&root);
    fs::rename(&version, &moved).unwrap();
    symlink(&moved, &version).unwrap();
    assert_eq!(launch_of(&root), None);
}
