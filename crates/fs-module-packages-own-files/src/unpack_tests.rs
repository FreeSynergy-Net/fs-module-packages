//! Pattern: none (tests of one function). The unpacking never overwrites a file and never leaves the folder it was given.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;

use super::unpack_into;

fn tar_of_one(path: &str, content: &str) -> Vec<u8> {
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    let mut h = tar::Header::new_gnu();
    h.set_size(content.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, path, content.as_bytes()).unwrap();
    b.into_inner().unwrap().finish().unwrap();
    raw
}

#[test]
fn a_folder_that_is_there_already_is_refused_and_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("other"), "not ours").unwrap();
    let refused = unpack_into(&tar_of_one("bin/prog", "x"), "tasks", &dest, &|| false);
    assert!(refused.is_err());
    assert_eq!(fs::read_to_string(dest.join("other")).unwrap(), "not ours");
    assert!(!dest.join("bin").exists());
}

#[test]
fn a_file_that_is_there_is_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("dest");
    fs::create_dir_all(dest.join("bin")).unwrap();
    fs::write(dest.join("bin/prog"), "mine").unwrap();
    let refused = unpack_into(&tar_of_one("bin/prog", "theirs"), "tasks", &dest, &|| false);
    assert!(refused.is_err());
    assert_eq!(fs::read_to_string(dest.join("bin/prog")).unwrap(), "mine");
}

#[test]
fn a_fresh_folder_gets_the_files_with_our_permission_bits() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("dest");
    unpack_into(&tar_of_one("bin/prog", "x"), "tasks", &dest, &|| false).unwrap();
    assert_eq!(fs::read_to_string(dest.join("bin/prog")).unwrap(), "x");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dest.join("bin/prog"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o7777, 0o644, "not runnable in the archive: 644");
    }
}
