//! Rows of the walk on real files below a folder the test owns (`from` = that folder, so the levels above it are not read).
//!
//! Pattern: Specification rows - a link at any level, a group- or world-writable level and a level not owned by root are refused,
//! level by level, in the order of the walk inside a level (link, write bits, owner), and only a regular file is a program. The folder lies below the target folder of the build, never
//! below the temporary folder of the system.

use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use super::walk;
use crate::PlaceRefusal;

/// A fresh folder (mode 0700) below the folder of the test binary (inside the build's target folder).
fn fresh() -> tempfile::TempDir {
    let exe = std::env::current_exe().expect("the test binary");
    let dir = tempfile::Builder::new()
        .prefix("fs-prove-walk-")
        .tempdir_in(exe.parent().expect("a folder"))
        .expect("a fresh folder");
    set_mode(dir.path(), 0o700);
    dir
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("mode");
}

/// `root/a/b/tool` with folders 0755 and the file 0755 (explicit modes, whatever the umask).
fn plain_tree(root: &Path) -> PathBuf {
    let b = root.join("a").join("b");
    fs::create_dir_all(&b).expect("folders");
    set_mode(&root.join("a"), 0o755);
    set_mode(&b, 0o755);
    let tool = b.join("tool");
    fs::write(&tool, b"#!\n").expect("file");
    set_mode(&tool, 0o755);
    tool
}

#[test]
fn a_plain_tree_of_this_user_passes_only_when_this_user_may_own_it() {
    let dir = fresh();
    let tool = plain_tree(dir.path());
    // root only: the first level below `from` is owned by this user, not by root (the tests never run as root)
    assert_eq!(
        walk::check(&tool, true, dir.path()),
        Err(PlaceRefusal::NotOwnedByRoot)
    );
    // root or this user: passes, and the identity is the one of the checked file
    let identity = walk::check(&tool, false, dir.path()).expect("a plain tree of ours");
    let meta = fs::metadata(&tool).expect("file");
    assert_eq!((identity.device, identity.inode), (meta.dev(), meta.ino()));
}

#[test]
fn a_folder_at_the_end_is_no_program() {
    let dir = fresh();
    let tool = plain_tree(dir.path());
    let folder = tool.parent().expect("a folder");
    assert_eq!(
        walk::check(folder, false, dir.path()),
        Err(PlaceRefusal::Unreadable)
    );
}

#[test]
fn a_symlink_at_any_level_is_refused() {
    let dir = fresh();
    let tool = plain_tree(dir.path());
    let root = dir.path();
    // a link as the first level below `from`, as a level in the middle and as the file itself (owner rule "root or this user",
    // so every level before the link passes and the link is what refuses)
    symlink(root.join("a"), root.join("first")).expect("link");
    symlink(root.join("a").join("b"), root.join("a").join("middle")).expect("link");
    symlink(&tool, root.join("a").join("b").join("last")).expect("link");
    for path in [
        root.join("first").join("b").join("tool"),
        root.join("a").join("middle").join("tool"),
        root.join("a").join("b").join("last"),
    ] {
        assert_eq!(
            walk::check(&path, false, root),
            Err(PlaceRefusal::LinkOnTheWay),
            "{}",
            path.display()
        );
    }
    // owner rule "root only": the link is the FIRST level read, so it refuses before any owner is looked at
    let first = root.join("first");
    assert_eq!(
        walk::check(&first.join("b").join("tool"), true, &first),
        Err(PlaceRefusal::LinkOnTheWay)
    );
}

#[test]
fn a_group_or_world_writable_folder_on_the_way_is_refused() {
    for mode in [0o775, 0o757, 0o777] {
        let dir = fresh();
        let tool = plain_tree(dir.path());
        let a = dir.path().join("a");
        set_mode(&a, mode);
        // a folder in the middle of the way
        assert_eq!(
            walk::check(&tool, false, dir.path()),
            Err(PlaceRefusal::WritableByOthers),
            "folder mode {mode:o}"
        );
        // owner rule "root only": the writable folder is the first level read, refused before its owner is looked at
        assert_eq!(
            walk::check(&tool, true, &a),
            Err(PlaceRefusal::WritableByOthers),
            "folder mode {mode:o}"
        );
    }
}

#[test]
fn a_group_or_world_writable_file_is_refused() {
    for mode in [0o775, 0o757] {
        let dir = fresh();
        let tool = plain_tree(dir.path());
        set_mode(&tool, mode);
        assert_eq!(
            walk::check(&tool, false, dir.path()),
            Err(PlaceRefusal::WritableByOthers),
            "file mode {mode:o}"
        );
    }
}

#[test]
fn a_missing_level_is_unreadable() {
    let dir = fresh();
    let missing = dir.path().join("nothing").join("tool");
    assert_eq!(
        walk::check(&missing, false, dir.path()),
        Err(PlaceRefusal::Unreadable)
    );
}
