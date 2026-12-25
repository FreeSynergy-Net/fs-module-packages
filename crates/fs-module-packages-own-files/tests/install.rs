#![cfg(unix)] // symbolic links of Unix: Windows port open

use std::fs;
use std::path::Path;

mod common;

use common::{NeverAsked, bytes, name, put, staged, system};
use fs_module_packages_system::Version;
use fs_module_packages_system::{Order, OsRefusalKind};

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);

fn active(root: &Path) -> String {
    fs::read_to_string(root.join("current/tasks/bin/prog")).unwrap()
}

#[test]
fn install_then_update_keeps_old_version_and_switches_current() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert_eq!(active(&root), "v1");
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    assert_eq!(active(&root), "v2");
    assert!(root.join("packages/tasks/1.0.0/bin/prog").exists());
}

#[test]
fn a_withdrawn_file_installs_nothing_and_leaves_the_link_where_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let next = bytes(tmp.path(), "two", "v2");
    let object = system(&root);
    let stage = staged(&next);
    stage.withdraw();
    let tasks = name("tasks");
    let r = object.place(&Order::new(&tasks, V2, &stage, ""), &NeverAsked::default());
    assert_eq!(r.unwrap_err().kind(), OsRefusalKind::Cancelled);
    assert_eq!(active(&root), "v1");
    assert_eq!(
        fs::read_dir(root.join("packages/tasks")).unwrap().count(),
        1
    );
}

#[test]
fn a_broken_archive_keeps_the_previous_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert!(put(&root, "tasks", V2, b"not a tarball").is_err());
    assert_eq!(active(&root), "v1");
    assert!(!root.join("packages/tasks/1.1.0").exists());
}

#[test]
fn failed_first_install_leaves_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    assert!(put(&root, "tasks", V1, b"nope").is_err());
    assert!(!root.join("current/tasks").exists());
    assert!(!root.join("packages/tasks/1.0.0").exists());
}

#[test]
fn a_wrapper_directory_named_after_the_package_is_stripped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    for entry in ["tasks-1.0.0-linux/", "tasks-1.0.0-linux/tasks"] {
        let mut h = tar::Header::new_gnu();
        h.set_mode(0o755);
        if entry.ends_with('/') {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_size(0);
            h.set_cksum();
            b.append_data(&mut h, entry, std::io::empty()).unwrap();
        } else {
            h.set_size(1);
            h.set_cksum();
            b.append_data(&mut h, entry, &b"x"[..]).unwrap();
        }
    }
    b.into_inner().unwrap().finish().unwrap();
    put(&root, "tasks", V1, &raw).unwrap();
    assert!(root.join("current/tasks/tasks").exists());
}

#[test]
fn reinstalling_the_same_version_with_a_broken_archive_keeps_the_working_install() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    // the version is already there: the archive is unpacked beside it to be compared; it cannot be read, so the install fails
    // and the working install is not touched, no temporary folder is left
    assert!(put(&root, "tasks", V1, b"nope").is_err());
    assert_eq!(
        fs::read_dir(root.join("packages/tasks")).unwrap().count(),
        1
    );
    assert_eq!(active(&root), "v1");
}

#[test]
fn a_relative_root_still_gives_working_links() {
    let tmp = tempfile::tempdir().unwrap();
    let link = tmp.path().join("root");
    // relative to the current directory of the test process
    let mut rel = std::path::PathBuf::new();
    for _ in std::env::current_dir().unwrap().components().skip(1) {
        rel.push("..");
    }
    rel.push(link.strip_prefix("/").unwrap());
    put(&rel, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert_eq!(active(&link), "v1");
}

#[test]
fn k8_the_state_is_absent_or_present_with_its_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let object = system(&root);
    assert_eq!(
        object.state(&name("tasks")).unwrap(),
        fs_module_packages_system::Presence::Absent
    );
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert_eq!(
        object.state(&name("tasks")).unwrap(),
        fs_module_packages_system::Presence::present("1.0.0")
    );
}
