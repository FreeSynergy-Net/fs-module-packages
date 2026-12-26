//! Rows of the trusted read of a small file: a good file is read; a link, a file open to others, a file of another owner, an
//! oversize file and a file in an untrusted folder are refused.
//!
//! Pattern: Conformance rows – the twins of one rule each.

#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use fs_package_core_service::trusted_file::{Untrusted, judge, read_trusted};

fn folder() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

fn file(dir: &Path, name: &str, text: &str, mode: u32) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn a_private_file_of_ours_is_read() {
    let dir = folder();
    let path = file(dir.path(), "a", "door=x\n", 0o600);
    assert_eq!(read_trusted(&path, 100).as_deref(), Ok("door=x\n"));
}

#[test]
fn a_link_is_refused_even_to_a_good_file() {
    let dir = folder();
    let target = file(dir.path(), "real", "x", 0o600);
    let link = dir.path().join("link");
    symlink(&target, &link).unwrap();
    assert_eq!(read_trusted(&link, 100), Err(Untrusted::Missing));
}

#[test]
fn a_file_open_to_group_or_others_is_refused() {
    let dir = folder();
    for mode in [0o640, 0o604, 0o620, 0o666] {
        let path = file(dir.path(), "open", "x", mode);
        assert_eq!(read_trusted(&path, 100), Err(Untrusted::Unsafe), "{mode:o}");
    }
}

#[test]
fn a_file_of_another_owner_is_refused() {
    // the owner is a parameter of the judgement: this user is 1000, the file says 1001
    assert_eq!(
        judge(true, 1001, 1000, 0o600, 1, 10),
        Err(Untrusted::Unsafe)
    );
    assert_eq!(judge(true, 1000, 1000, 0o600, 1, 10), Ok(()));
    assert_eq!(
        judge(false, 1000, 1000, 0o600, 1, 10),
        Err(Untrusted::Unsafe)
    );
}

#[test]
fn an_oversize_file_is_refused() {
    let dir = folder();
    let path = file(dir.path(), "big", "0123456789", 0o600);
    assert_eq!(read_trusted(&path, 9), Err(Untrusted::TooLong));
    assert_eq!(read_trusted(&path, 10).as_deref(), Ok("0123456789"));
}

#[test]
fn a_file_in_a_folder_others_can_write_is_refused() {
    let dir = folder();
    let open = dir.path().join("open");
    std::fs::create_dir(&open).unwrap();
    let path = file(&open, "a", "x", 0o600);
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(read_trusted(&path, 100), Err(Untrusted::Folder));
}
