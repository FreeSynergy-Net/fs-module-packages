//! Rows of the installed program file read: the frontends, the module needs and the digest of the file of a good program file; one
//! closed word for a missing, a refused (bad text, a link, too long) and a mismatching file; nothing of the text in the answer.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

use std::path::Path;

use fs_package_core_service::program_read::{
    MISMATCH, MISSING, NEEDS_NOT_DECLARED, ProgramFact, REFUSED, read_installed, relative_path,
};

const PACKAGE: &str = "fs-contacts";

fn program(name: &str, version: &str) -> String {
    format!(
        "format = \"fsp/1\"\nrole = \"program\"\n\n[program]\nname = \"{name}\"\nversion = \"{version}\"\ntitle = \"contacts-title\"\nicon = \"address-book\"\n\n[[module]]\nname = \"person\"\nrequires = \">=0.0.5, <0.1.0\"\n\n[[frontend]]\nname = \"contacts-list\"\nhost = \"fs-forms-run\"\ndescription = \"forms/contacts-list.toml\"\nstart = true\n"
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
fn a_good_program_file_gives_the_frontends_the_module_needs_and_the_digest_of_the_file() {
    let dir = folder();
    let text = program("contacts", "0.0.1");
    put(dir.path(), text.as_bytes());
    let ProgramFact::Read {
        frontends,
        modules,
        sha256,
    } = read_installed(dir.path(), PACKAGE, "0.0.1")
    else {
        panic!("the program file reads");
    };
    assert_eq!(frontends, "contacts-list host=fs-forms-run (start)");
    assert_eq!(modules, "person >=0.0.5, <0.1.0");
    assert_eq!(sha256.len(), 64);
    assert!(sha256.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn a_missing_program_file_is_one_word_and_no_facts() {
    let dir = folder();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        ProgramFact::Word(MISSING)
    );
}

#[test]
fn a_program_file_of_another_program_or_version_is_a_mismatch() {
    let dir = folder();
    put(dir.path(), program("other", "0.0.1").as_bytes());
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        ProgramFact::Word(MISMATCH)
    );
    put(dir.path(), program("contacts", "0.0.2").as_bytes());
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        ProgramFact::Word(MISMATCH)
    );
}

#[test]
fn bad_text_not_utf8_and_a_too_long_text_are_refused() {
    let dir = folder();
    for bytes in [
        b"not = [toml".to_vec(),
        vec![0xff, 0xfe, 0x00],
        vec![b'#'; 64 * 1024 + 1],
        program("contacts", "0.0.1")
            .replace("fsp/1", "fsp/9")
            .into_bytes(),
    ] {
        put(dir.path(), &bytes);
        assert_eq!(
            read_installed(dir.path(), PACKAGE, "0.0.1"),
            ProgramFact::Word(REFUSED)
        );
    }
}

#[test]
fn a_link_in_the_path_or_for_the_file_is_never_followed() {
    use std::os::unix::fs::symlink;
    let elsewhere = folder();
    put(elsewhere.path(), program("contacts", "0.0.1").as_bytes());
    // the file itself is a link to a good program file
    let dir = folder();
    let file = dir.path().join(relative_path(PACKAGE));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    symlink(elsewhere.path().join(relative_path(PACKAGE)), &file).unwrap();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        ProgramFact::Word(REFUSED)
    );
    // a folder of the path is a link
    let dir = folder();
    symlink(
        elsewhere.path().join("programs"),
        dir.path().join("programs"),
    )
    .unwrap();
    assert_eq!(
        read_installed(dir.path(), PACKAGE, "0.0.1"),
        ProgramFact::Word(REFUSED)
    );
    // the program folder itself is a link
    let holder = folder();
    let link = holder.path().join("current");
    symlink(elsewhere.path(), &link).unwrap();
    assert_eq!(
        read_installed(&link, PACKAGE, "0.0.1"),
        ProgramFact::Word(REFUSED)
    );
}

#[test]
fn a_program_without_a_module_says_the_needs_are_not_declared_never_an_empty_list() {
    let dir = folder();
    let text = program("contacts", "0.0.1").replace(
        "[[module]]\nname = \"person\"\nrequires = \">=0.0.5, <0.1.0\"\n\n",
        "",
    );
    assert!(!text.contains("[[module]]"));
    put(dir.path(), text.as_bytes());
    let ProgramFact::Read { modules, .. } = read_installed(dir.path(), PACKAGE, "0.0.1") else {
        panic!("the program file reads");
    };
    assert_eq!(modules, NEEDS_NOT_DECLARED);
}
