//! The action names the program the privilege part of the OS builds its pkexec line for: one path, said once on each side.
//!
//! Pattern: Black box across the two crates - the line of the Linux node is built for a tool made up under the path of the policy.
#![cfg(all(target_os = "linux", fs_core_os_fake))]

use std::path::Path;

use fs_core_os::{ElevatedCommand, PlanId, TrustedTool, this_node};
use fs_module_packages_helper::EXEC_PATH;

#[test]
fn the_privilege_line_runs_the_program_the_policy_names() {
    let tool = TrustedTool::made_up_for_kit(Path::new(EXEC_PATH));
    let id = PlanId::of_plan(b"a plan");
    let line = this_node()
        .privilege()
        .argv_for(&ElevatedCommand::new(&tool, id))
        .expect("the node builds the line for the helper of the policy");
    assert_eq!(line.len(), 3);
    assert_eq!(line[0], "/usr/bin/pkexec");
    assert_eq!(line[1], EXEC_PATH);
    assert_eq!(line[2].to_string_lossy(), id.to_hex());
}
