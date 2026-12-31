//! Rows of the installed layout read: the host, the module needs and the digest of the file of a good layout; one closed word for a
//! missing, a refused (bad text, a link, too long) and a mismatching layout; nothing of the text in the answer.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

use std::path::Path;

use fs_package_core_service::layout_read::{
    LayoutFact, MISMATCH, MISSING, NEEDS_NOT_DECLARED, REFUSED, read_installed, relative_path,
};

const PACKAGE: &str = "fs-contacts";

fn layout(program: &str, version: &str) -> String {
    format!(
        "[layout]\nformat = 3\nname = \"fs-contacts-layout\"\nprogram = \"{program}\"\nversion = \"{version}\"\nhost = \"fs-forms-run\"\n\n[[module]]\nname = \"person\"\nrequires = \">=0.0.5, <0.1.0\"\n\n[[file]]\nrole = \"exchange\"\nfrontend = \"contacts-list\"\npath = \"forms/contacts-list.toml\"\ncovers = \"all\"\n"
    )
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

fn put(root: &Path, text: &[u8]) {
    let file = root.join(relative_path(PACKAGE));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_good_layout_gives_the_host_the_module_needs_and_the_digest_of_the_file() {
    let dir = folder();
    let text = layout("contacts", "0.0.1");
    put(dir.path(), text.as_bytes());
    let LayoutFact::Read {
        host,
        modules,
        sha256,
    } = read_installed(dir.path(), PACKAGE, "0.0.1")
    else {
        panic!("the layout reads");
    };
    assert_eq!(host, "fs-forms-run");
    assert_eq!(modules, "person >=0.0.5, <0.1.0");
    assert_eq!(sha256.len(), 64);
    assert!(sha256.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn a_missing_layout_is_one_word_and_no_host() {
    let dir = folder();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        LayoutFact::Word(MISSING)
    );
}

#[test]
fn a_layout_of_another_program_or_version_is_a_mismatch() {
    let dir = folder();
    put(dir.path(), layout("other", "0.0.1").as_bytes());
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        LayoutFact::Word(MISMATCH)
    );
    put(dir.path(), layout("contacts", "0.0.2").as_bytes());
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        LayoutFact::Word(MISMATCH)
    );
}

#[test]
fn bad_text_not_utf8_and_a_too_long_text_are_refused() {
    let dir = folder();
    for bytes in [
        b"not = [toml".to_vec(),
        vec![0xff, 0xfe, 0x00],
        vec![b'#'; 64 * 1024 + 1],
        layout("contacts", "0.0.1")
            .replace("format = 3", "format = 2")
            .into_bytes(),
    ] {
        put(dir.path(), &bytes);
        assert_eq!(
            read_installed(dir.path(), PACKAGE, "0.0.1"),
            LayoutFact::Word(REFUSED)
        );
    }
}

#[test]
fn a_link_in_the_path_or_for_the_file_is_never_followed() {
    use std::os::unix::fs::symlink;
    let elsewhere = folder();
    put(elsewhere.path(), layout("contacts", "0.0.1").as_bytes());
    // the file itself is a link to a good layout
    let dir = folder();
    let file = dir.path().join(relative_path(PACKAGE));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    symlink(elsewhere.path().join(relative_path(PACKAGE)), &file).unwrap();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        LayoutFact::Word(REFUSED)
    );
    // a folder of the path is a link
    let dir = folder();
    symlink(
        elsewhere.path().join("packaging"),
        dir.path().join("packaging"),
    )
    .unwrap();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        LayoutFact::Word(REFUSED)
    );
    // the program folder itself is a link
    let holder = folder();
    let link = holder.path().join("current");
    symlink(elsewhere.path(), &link).unwrap();
    assert_eq!(
        read_installed(&link, PACKAGE, "0.0.1"),
        LayoutFact::Word(REFUSED)
    );
}

#[test]
fn a_layout_without_a_module_says_the_needs_are_not_declared_never_an_empty_list() {
    let dir = folder();
    let text = layout("contacts", "0.0.1").replace(
        "[[module]]\nname = \"person\"\nrequires = \">=0.0.5, <0.1.0\"\n\n",
        "",
    );
    assert!(!text.contains("[[module]]"));
    put(dir.path(), text.as_bytes());
    let LayoutFact::Read { modules, .. } = read_installed(dir.path(), PACKAGE, "0.0.1") else {
        panic!("the layout reads");
    };
    assert_eq!(modules, NEEDS_NOT_DECLARED);
}
