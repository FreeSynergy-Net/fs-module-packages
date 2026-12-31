//! Rows of the dev handover: the trusted open and the ONE dev root. A tree or a feed outside the root is refused, as is a link, a file
//! open to others and a part named `..`.
//!
//! Pattern: Conformance rows – twins of one rule each.

#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use fs_package_core_service::setup::{HANDOVER, from_folder, inside};

/// A handover text whose door part is well formed hex of the right sizes (the key is not checked here: the row fails before or after it).
fn text(feed: &Path, tree: &Path) -> String {
    format!(
        "door=host-package:{}:{}\nfeed={}\ntree={}\nowner=person:a\n",
        "00".repeat(32),
        "00".repeat(80),
        feed.display(),
        tree.display()
    )
}

struct Rig {
    root: tempfile::TempDir,
    module: PathBuf,
}

fn rig() -> Rig {
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let module = root.path().join("install/package");
    std::fs::create_dir_all(&module).unwrap();
    Rig { root, module }
}

fn put(rig: &Rig, text: &str, mode: u32) {
    let path = rig.module.join(HANDOVER);
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn refused(rig: &Rig) -> String {
    from_folder(&rig.module, rig.root.path()).err().unwrap().0
}

#[test]
fn inside_is_below_the_root_in_plain_form_only() {
    let root = Path::new("/dev/root");
    assert!(inside(root, Path::new("/dev/root/tree")));
    assert!(!inside(root, Path::new("/dev/other/tree")));
    assert!(!inside(root, Path::new("/dev/rootless")));
    assert!(!inside(root, Path::new("/dev/root/../other")));
    assert!(!inside(root, Path::new("tree")));
}

#[test]
fn a_tree_outside_the_dev_root_is_refused() {
    let rig = rig();
    let outside = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    put(
        &rig,
        &text(&rig.root.path().join("feed"), outside.path()),
        0o600,
    );
    assert!(refused(&rig).contains("outside the dev root"));
}

#[test]
fn a_feed_outside_the_dev_root_is_refused() {
    let rig = rig();
    let outside = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    put(
        &rig,
        &text(outside.path(), &rig.root.path().join("tree")),
        0o600,
    );
    assert!(refused(&rig).contains("outside the dev root"));
}

#[test]
fn a_tree_that_climbs_out_with_a_dotdot_is_refused() {
    let rig = rig();
    let climbing = rig.root.path().join("tree/../../elsewhere");
    put(&rig, &text(&rig.root.path().join("feed"), &climbing), 0o600);
    assert!(refused(&rig).contains("outside the dev root"));
}

#[test]
fn a_handover_open_to_others_is_not_trusted() {
    let rig = rig();
    put(
        &rig,
        &text(&rig.root.path().join("feed"), &rig.root.path().join("tree")),
        0o644,
    );
    assert!(refused(&rig).contains("not trusted"));
}

#[test]
fn a_handover_that_is_a_link_is_not_trusted() {
    let rig = rig();
    let real = rig.root.path().join("real.txt");
    std::fs::write(
        &real,
        text(&rig.root.path().join("feed"), &rig.root.path().join("tree")),
    )
    .unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    symlink(&real, rig.module.join(HANDOVER)).unwrap();
    assert!(refused(&rig).contains("not trusted"));
}

#[test]
fn a_trusted_handover_inside_the_root_is_accepted_as_far_as_the_door_part() {
    let rig = rig();
    put(
        &rig,
        &text(&rig.root.path().join("feed"), &rig.root.path().join("tree")),
        0o600,
    );
    // the all-zero key is not a point on the curve or is accepted; either way the refusal is NOT about trust or the root
    let why = from_folder(&rig.module, rig.root.path()).err().map(|e| e.0);
    assert!(why.is_none_or(|text| !text.contains("not trusted") && !text.contains("outside")));
}
