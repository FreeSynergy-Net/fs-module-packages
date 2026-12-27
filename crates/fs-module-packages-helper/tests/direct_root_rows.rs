//! A program the OS node does not list is never started by the direct privilege, however harmless it is.
//!
//! Pattern: Black box - `/usr/bin/true` is made up as a tool (kit, test cfg only); the judging again from the root refuses it (it is on no
//! list of the node), so nothing starts. The start itself has its rows inside the crate (`root.rs`).
#![cfg(all(target_os = "linux", fs_core_os_fake))]

use std::path::Path;

use fs_core_os::{Argument, ElevatedRun, Privilege as _, TrustedTool};
use fs_core_value::{CheckedName as _, PackageName};
use fs_module_packages_helper::DirectRoot;

#[test]
fn a_tool_that_is_on_no_list_is_not_started() {
    let run = ElevatedRun::new(
        TrustedTool::made_up_for_kit(Path::new("/usr/bin/true")),
        vec![
            Argument::EndOfOptions,
            Argument::Package(PackageName::parse("tasks").expect("a name")),
        ],
    )
    .expect("a run");
    assert!(DirectRoot::new().ask(&run).is_err());
}
