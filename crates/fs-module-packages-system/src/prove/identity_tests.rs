//! Rows of the identity floor.
//!
//! Pattern: Specification rows - a file with the identity of a launcher is a launcher under any name.

use std::os::unix::fs::MetadataExt as _;

use crate::FileIdentity;

#[test]
fn a_file_with_the_identity_of_sh_is_a_launcher_under_any_name() {
    let sh = std::fs::metadata("/usr/bin/sh").expect("a shell");
    let same = FileIdentity {
        device: sh.dev(),
        inode: sh.ino(),
    };
    assert!(super::walk::is_launcher_file(same));
    let true_ = std::fs::metadata("/usr/bin/true").expect("true");
    let other = FileIdentity {
        device: true_.dev(),
        inode: true_.ino(),
    };
    assert!(
        !super::walk::is_launcher_file(other),
        "an ordinary tool is no launcher"
    );
}
