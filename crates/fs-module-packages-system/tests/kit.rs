//! Rows of the kit of the package kinds (feature `kit`): the spy on the elevated runs, the stage entry and the scratch folder.

#![cfg(all(unix, feature = "kit"))]
#![allow(clippy::result_large_err)]

use std::sync::{Arc, Mutex};

use fs_module_packages_system::kit::{Agreeing, bench_folder, staged};
use fs_module_packages_system::{
    Argument, ElevatedRun, Ended, PackageName, Privilege as _, ProgramOrigin, TrustedProgram,
};

fn run() -> ElevatedRun {
    let tool =
        TrustedProgram::made_up_for_kit("/usr/bin/apt-get".into(), ProgramOrigin::SystemTool);
    ElevatedRun::made_up_for_kit(
        tool,
        vec![
            Argument::Flag("remove"),
            Argument::EndOfOptions,
            Argument::Package(PackageName::new("tasks").unwrap()),
        ],
    )
    .expect("a tool of the system")
}

#[test]
fn a_run_that_works_is_written_down_and_changes_the_pretended_system() {
    let changed = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&changed);
    let host = Agreeing::new(move |args| seen.lock().unwrap().push(args.to_vec()));
    let done = host.ask(&run()).expect("the person agrees");
    assert_eq!(done.ended(), Ended::Succeeded);
    let ran = host.ran();
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].program, "/usr/bin/apt-get");
    assert_eq!(ran[0].args, ["remove", "--", "tasks"]);
    assert_eq!(ran[0].typed.len(), 3, "the typed arguments are kept");
    assert_eq!(*changed.lock().unwrap(), [vec!["remove", "--", "tasks"]]);
}

#[test]
fn a_failing_or_timing_out_run_is_written_down_and_changes_nothing() {
    let changed = Arc::new(Mutex::new(0_u32));
    let seen = Arc::clone(&changed);
    let host = Agreeing::new(move |_| *seen.lock().unwrap() += 1);
    host.fail();
    assert_eq!(host.ask(&run()).unwrap().ended(), Ended::Failed);
    host.time_out();
    assert_eq!(host.ask(&run()).unwrap().ended(), Ended::TimedOut);
    assert_eq!(host.ran().len(), 2, "both runs are on record");
    assert_eq!(*changed.lock().unwrap(), 0, "neither changed the system");
}

#[test]
fn a_stage_entry_holds_exactly_the_bytes_it_was_made_of() {
    let entry = staged(b"tasks|1.0.0");
    assert_eq!(entry.bytes(), b"tasks|1.0.0");
}

#[test]
fn a_bench_is_a_fresh_folder_below_the_test_binary_and_never_below_tmp() {
    let bench = bench_folder("fs-kit-");
    let exe = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    assert!(
        bench
            .files
            .starts_with(std::fs::canonicalize(&exe).unwrap())
    );
    assert!(!bench.files.starts_with("/tmp"));
    assert!(bench.clean(), "a folder that is not there holds nothing");
    std::fs::create_dir_all(&bench.files).unwrap();
    std::fs::write(bench.files.join("left-over"), b"x").unwrap();
    assert!(!bench.clean());
    let other = bench_folder("fs-kit-");
    assert_ne!(bench.files, other.files);
}
