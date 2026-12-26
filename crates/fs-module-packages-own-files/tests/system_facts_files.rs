#![cfg(unix)] // installs through the symbolic link of Unix: Windows port open
//! What the kind says of an installed package from its list of files: the files, where it came from, and a refusal where the list is
//! missing or damaged (never an empty list).

mod common;

use std::fs;
use std::path::Path;

use common::{Idle, bytes, name, put, tar_of};
use fs_module_packages_own_files::OwnFiles;
use fs_module_packages_system::{
    Fingerprint, InstallScope, Origin, OsRefusalKind, PackageSystem, Version,
};

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);

fn kind(root: &Path) -> OwnFiles {
    OwnFiles::new(root, Box::new(Idle)).unwrap()
}

fn installed(tmp: &Path) -> std::path::PathBuf {
    let root = tmp.join("root");
    put(&root, "tasks", V1, &bytes(tmp, "a", "v1")).unwrap();
    root
}

#[test]
fn an_absent_package_is_not_found_and_says_nothing_of_its_origin() {
    let tmp = tempfile::tempdir().unwrap();
    let object = kind(&tmp.path().join("root"));
    let tasks = name("tasks");
    assert_eq!(
        object.files(&tasks).unwrap_err().kind(),
        OsRefusalKind::NotFound
    );
    assert_eq!(object.origin(&tasks).unwrap(), Origin::Unknown);
    assert!(object.launchable(&tasks).unwrap().is_none());
}

#[test]
fn an_installed_package_lists_its_real_absolute_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let listed = kind(&root).files(&name("tasks")).unwrap();
    let wanted = std::path::absolute(&root)
        .unwrap()
        .join("packages/tasks/1.0.0/bin/prog");
    assert_eq!(listed.paths(), [wanted]);
    assert_eq!(listed.scope(), InstallScope::ThisUser);
}

#[test]
fn with_two_versions_kept_only_the_active_one_is_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let more = tar_of(&[("bin/prog", "v2"), ("share/readme", "r")]);
    put(&root, "tasks", V2, &more).unwrap();
    let object = kind(&root);
    assert_eq!(object.kept(&name("tasks")).unwrap(), vec![V1]);
    let listed = object.files(&name("tasks")).unwrap();
    assert_eq!(listed.paths().len(), 2);
    assert!(
        listed
            .paths()
            .iter()
            .all(|p| p.starts_with(root.canonicalize().unwrap().join("packages/tasks/1.1.0")))
    );
}

#[test]
fn a_damaged_ledger_is_a_refusal_never_an_empty_list() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    fs::write(root.join("manifests/tasks.toml"), "not = [a list").unwrap();
    let object = kind(&root);
    let tasks = name("tasks");
    assert_eq!(
        object.files(&tasks).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
    assert_eq!(
        object.origin(&tasks).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
    assert_eq!(
        object.launchable(&tasks).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
}

#[test]
fn without_a_list_nothing_is_listed_and_nothing_is_claimed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    fs::remove_file(root.join("manifests/tasks.toml")).unwrap();
    let object = kind(&root);
    let tasks = name("tasks");
    assert_eq!(
        object.files(&tasks).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
    assert_eq!(object.origin(&tasks).unwrap(), Origin::Unknown);
    assert!(object.launchable(&tasks).unwrap().is_none());
}

#[test]
fn the_origin_is_the_signer_and_the_source_the_list_kept_at_install() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let origin = kind(&root).origin(&name("tasks")).unwrap();
    assert!(origin.signed_by(&Fingerprint::parse(&"0".repeat(40)).unwrap()));
    assert!(!origin.signed_by(&Fingerprint::parse(&"1".repeat(40)).unwrap()));
    assert_eq!(
        origin.reply(),
        format!("known fingerprint:{} repo:test", "0".repeat(40))
    );
}

#[test]
fn a_list_made_afterwards_has_no_signer_so_the_origin_is_unknown() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let text = fs::read_to_string(root.join("manifests/tasks.toml")).unwrap();
    let signer = text.lines().find(|l| l.starts_with("signer")).unwrap();
    fs::write(
        root.join("manifests/tasks.toml"),
        text.replace(signer, "signer = \"\"")
            .replace("\"installed\"", "\"retroactive\""),
    )
    .unwrap();
    assert_eq!(kind(&root).origin(&name("tasks")).unwrap(), Origin::Unknown);
}
