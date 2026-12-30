#![cfg(unix)] // symbolic links, modes and processes of Unix: Windows port open
//! A reinstall over a changed tree, and what each changed file is told as: the repair side of the list of files.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{bytes, put};
use fs_core_value::Version;
use fs_module_packages_own_files::{Verdict, verify};

fn none(_: &str) -> String {
    String::new()
}

fn install(tmp: &Path, name: &str, v: &Version, content: &str) -> PathBuf {
    let root = tmp.join("root");
    put(
        &root,
        name,
        v.clone(),
        &bytes(tmp, &format!("{name}-{v}"), content),
    )
    .unwrap();
    root
}

fn list_clean(root: &Path) -> bool {
    verify(root, None, &none).unwrap()[0].is_clean()
}

#[test]
fn a_reinstall_over_a_changed_tree_repairs_it_and_never_lists_the_changed_content_as_original() {
    let tmp = tempfile::tempdir().unwrap();
    let root = install(tmp.path(), "prog", &Version::new(1, 0, 0), "original");
    let file = root.join("packages/prog/1.0.0/bin/prog");
    fs::write(&file, "evil").unwrap();
    fs::write(root.join("packages/prog/1.0.0/bin/stranger"), "x").unwrap();
    // the version folder is there already: it is NOT trusted, the archive is unpacked and compared
    let again = bytes(tmp.path(), "again", "original");
    put(&root, "prog", Version::new(1, 0, 0), &again).unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "original",
        "the changed file is back as the archive has it"
    );
    assert!(
        !root.join("packages/prog/1.0.0/bin/stranger").exists(),
        "the stranger is gone with the old tree"
    );
    assert_eq!(
        names(&root.join("packages/prog")),
        ["1.0.0"],
        "no temporary or old folder is left"
    );
    assert!(
        list_clean(&root),
        "clean now, and only because the tree is the archive's"
    );
    // counter-proof: the same list over the evil content would not be clean
    fs::write(&file, "evil").unwrap();
    assert!(!list_clean(&root));
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn listed(tmp: &Path) -> PathBuf {
    let root = install(tmp, "prog", &Version::new(1, 0, 0), "original");
    assert!(list_clean(&root), "counter-proof: untouched is clean");
    root
}

fn verdict(root: &Path) -> Verdict {
    verify(root, None, &none).unwrap()[0].files[0].1
}

#[test]
fn another_mode_a_setuid_bit_a_link_for_the_file_and_an_unreadable_file_are_each_told() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = listed(tmp.path());
    let file = root.join("packages/prog/1.0.0/bin/prog");

    fs::set_permissions(&file, fs::Permissions::from_mode(0o4755)).unwrap();
    assert_eq!(verdict(&root), Verdict::Mode, "setuid is never allowed");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        verdict(&root),
        Verdict::Mode,
        "other permission bits than listed"
    );
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(verdict(&root), Verdict::Intact);

    // the file replaced by a link to a copy with the same content
    let copy = tmp.path().join("copy");
    fs::copy(&file, &copy).unwrap();
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&copy, &file).unwrap();
    assert_eq!(verdict(&root), Verdict::Type);
    fs::remove_file(&file).unwrap();
    fs::copy(&copy, &file).unwrap();
    assert_eq!(verdict(&root), Verdict::Intact);

    // not readable (a test run by root reads it anyway, so then there is nothing to tell)
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    let v = verdict(&root);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    if !fs::File::open(&file).is_ok_and(|_| v == Verdict::Mode) {
        assert_eq!(v, Verdict::Unreadable);
    }
    // gone is gone
    fs::remove_file(&file).unwrap();
    assert_eq!(verdict(&root), Verdict::Missing);
}

#[test]
fn a_stranger_in_the_package_folder_is_an_extra_warning_and_not_a_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let root = listed(tmp.path());
    let dir = root.join("packages/prog/1.0.0");
    fs::write(dir.join("bin/added"), "x").unwrap();
    std::os::unix::fs::symlink("/etc/hostname", dir.join("bin/link")).unwrap();
    let r = &verify(&root, None, &none).unwrap()[0];
    assert!(r.is_clean(), "every listed file is as it was");
    assert_eq!(r.extra, ["bin/added", "bin/link"]);
}

#[test]
fn a_reinstall_over_a_changed_mode_repairs_it() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = listed(tmp.path());
    let file = root.join("packages/prog/1.0.0/bin/prog");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o4755)).unwrap();
    let again = bytes(tmp.path(), "again", "original");
    put(&root, "prog", Version::new(1, 0, 0), &again).unwrap();
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o7777,
        0o755
    );
    assert!(list_clean(&root));
}

#[test]
fn a_setuid_bit_is_told_even_when_the_list_has_no_mode_or_lists_the_bit_itself() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = listed(tmp.path());
    let file = root.join("packages/prog/1.0.0/bin/prog");
    let store = fs_module_packages_own_files::ManifestStore::new(&root);
    for listed_mode in [0, 0o4755] {
        let mut manifest = store.load("prog").unwrap().unwrap();
        manifest.files[0].mode = listed_mode;
        store.save(&manifest).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o4755)).unwrap();
        assert_eq!(verdict(&root), Verdict::Mode, "listed mode {listed_mode:o}");
        // counter-proof: without the bit the same list says intact (a listed mode of 0 means "the system has none")
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        if listed_mode == 0 {
            assert_eq!(verdict(&root), Verdict::Intact);
        }
    }
}
