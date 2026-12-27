//! The stage folder of the rpm installer is judged through the floor of root's own state, the whole way, or the installer is not made.
//!
//! Pattern: Black box on the constructor - this run is no root, so no folder of it is root's state; every place below must be refused and
//! nothing may be created at a place that is not root's.
#![cfg(all(target_os = "linux", feature = "rpm"))]

use std::path::Path;

use fs_module_packages_helper::RpmInstaller;

#[test]
fn a_stage_folder_that_is_not_below_roots_state_is_refused_and_nothing_is_made() {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a folder");
    let stage = folder.path().join("install-stage");
    assert!(RpmInstaller::at(&stage).is_err());
    assert!(
        !stage.exists(),
        "nothing is made at a place that is not root's"
    );
}

#[test]
fn a_place_that_is_not_there_or_has_no_parent_is_refused() {
    assert!(RpmInstaller::at(Path::new("/nonexistent/install-stage")).is_err());
    assert!(RpmInstaller::at(Path::new("/")).is_err());
}

#[test]
fn the_real_place_is_refused_where_root_made_no_state_folder() {
    if Path::new("/var/lib/freesynergy").exists() {
        return;
    }
    assert!(RpmInstaller::at(Path::new("/var/lib/freesynergy/install-stage")).is_err());
}
