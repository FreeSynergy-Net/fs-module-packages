//! The rows ported from `fs-os-rpm`: the lines for `rpm` and `dnf`, reading their answers, and the one elevated command.
//!
//! Pattern: Test Double - the rules of the apply side (the file is what was asked, it must have arrived, put back) are `Native`'s;
//! here is only what is the `rpm` kind's own. The line of an elevated run now stands `--` before the first file or name (stricter than
//! the old kind, which had no marker), and it never takes weak dependencies. Written with AI help (Claude Sonnet 5.5).
use std::path::Path;

use fs_core_os::{Order, OsRefusalKind, PackageSystem as _};
use fs_core_value::{CheckedName as _, PackageName, Version};

use crate::flags::INSTALL;
use crate::test_kit::{Bench, name};
use fs_core_os::kit::staged;

#[test]
fn the_files_of_a_transaction_are_one_run_as_root() {
    let bench = Bench::new();
    let (tasks, notes) = (name(), PackageName::parse("notes").unwrap());
    let (a, b) = (staged(b"tasks|1.0.0"), staged(b"notes|1.0.0"));
    let one = Version::new(1, 0, 0);
    let orders = [
        Order::new(&tasks, one.clone(), &a, ""),
        Order::new(&notes, one, &b, ""),
    ];
    assert_eq!(
        bench.object.commit(&orders, bench.privilege()).unwrap(),
        "tasks=1.0.0 notes=1.0.0"
    );
    let runs = bench.as_root();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].program, "/usr/bin/dnf5");
    assert_eq!(runs[0].args[..INSTALL.len()], INSTALL);
    assert_eq!(runs[0].args[INSTALL.len()], "--");
    assert_eq!(runs[0].args.len(), INSTALL.len() + 1 + 2);
    assert!(bench.clean());
}

#[test]
fn the_file_is_asked_and_handed_to_dnf_as_the_one_elevated_command_and_removed_afterwards() {
    let bench = Bench::new();
    assert_eq!(bench.place("tasks|1.0.0"), Ok(()));
    let calls = bench.calls();
    let asked = calls
        .iter()
        .find(|c| c.args.first().map(String::as_str) == Some("-qp"))
        .expect("the file was asked");
    assert_eq!(asked.program, "/usr/bin/rpm");
    assert_eq!(
        asked.args[..4],
        ["-qp", "--nomanifest", "--qf", "%{NAME}|%{VERSION}\\n"]
    );
    let run = &bench.as_root()[0];
    assert_eq!(run.program, "/usr/bin/dnf5");
    assert_eq!(run.args[..INSTALL.len()], INSTALL);
    assert_eq!(run.args[INSTALL.len()], "--");
    assert_eq!(run.args.len(), INSTALL.len() + 2);
    let file = Path::new(&run.args[INSTALL.len() + 1]);
    assert!(file.is_absolute() && file.extension() == Some("rpm".as_ref()));
    assert_eq!(asked.args[4], run.args[INSTALL.len() + 1]);
    assert_eq!(run.file.as_deref(), Some(&b"tasks|1.0.0"[..]));
    // the program of every start is a constant: nothing else ran as root
    assert!(calls.iter().all(|c| c.program != "/usr/bin/pkexec"));
    assert!(bench.clean());
}

#[test]
fn a_file_that_does_not_hold_what_was_asked_never_reaches_dnf() {
    let bench = Bench::new();
    for file in ["other|1.0.0", "tasks|2.0.0"] {
        assert_eq!(bench.place(file), Err("not-the-named-package".into()));
    }
    for said in [(0, ""), (0, "tasks|1.0.0\ntasks|1.0.0\n"), (0, "tasks\n")] {
        bench.set(|s| s.file = Some((said.0, said.1.into())));
        assert_eq!(bench.place("tasks|1.0.0"), Err("unreadable-package".into()));
    }
    bench.set(|s| s.file = Some((1, String::new())));
    assert_eq!(bench.place("tasks|1.0.0"), Err("rpm 1: boom".into()));
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn a_failing_dnf_is_reported_and_leaves_no_file() {
    let bench = Bench::new();
    bench.set(|s| s.root = 126);
    assert_eq!(bench.place("tasks|1.0.0"), Err("dnf failed".into()));
    assert!(bench.clean());
}

#[test]
fn removing_takes_the_line_for_dnf() {
    let bench = Bench::new();
    bench.set(|s| {
        s.installed.insert("tasks".into(), "26.11_6".into());
    });
    bench.object.remove(&name(), bench.privilege()).unwrap();
    let run = &bench.as_root()[0];
    assert_eq!(run.program, "/usr/bin/dnf5");
    assert_eq!(run.args, ["remove", "-y", "--", "tasks"]);
}

#[test]
fn the_system_says_what_is_installed_and_whose_a_file_is() {
    let bench = Bench::new();
    let says = |code, out: &str| bench.set(|s| s.query = Some((code, out.into())));
    let rpm = bench.object.system();
    says(0, "tasks|0.1.0~rc.6\n");
    assert_eq!(
        rpm.installed_version(&name()),
        Version::parse("0.1.0-rc.6").ok()
    );
    says(0, "tasks|1.0.0\ntasks|2.0.0\n");
    assert_eq!(rpm.installed_version(&name()), None);
    says(0, "other|1.0.0\n");
    let refused = bench.object.remove(&name(), bench.privilege()).unwrap_err();
    assert_eq!(refused.detail(), "rpm: boom");
    says(2, "");
    let refused = bench.object.remove(&name(), bench.privilege()).unwrap_err();
    assert_eq!(refused.detail(), "rpm: boom");
    says(0, "tasks 1.0.0-1\n");
    assert_eq!(
        rpm.owner_of(Path::new("/usr/bin/tasks")),
        Some("tasks 1.0.0-1".into())
    );
    says(1, "");
    assert_eq!(rpm.installed_version(&name()), None);
    assert_eq!(rpm.owner_of(Path::new("/usr/bin/tasks")), None);
    assert_eq!(bench.as_root().len(), 0);
}

#[test]
fn removing_what_the_system_does_not_have_is_not_found_and_runs_nothing() {
    let bench = Bench::new();
    let refused = bench.object.remove(&name(), bench.privilege()).unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::NotFound);
    assert!(bench.as_root().is_empty());
}

/// K14, the row `check_prepared_drop` of the kit of fs-core-os: a prepared file exists while its value does and is gone when it is
/// dropped; also after the value was read.
#[test]
fn k14_a_prepared_file_is_removed_when_it_is_dropped() {
    let bench = Bench::new();
    let rpm = bench.object.system();
    let waiting = || std::fs::read_dir(&bench.files).map_or(0, std::iter::Iterator::count);
    let broken = fs_core_os::kit::check_prepared_drop(rpm, &waiting, &name(), b"tasks|1.0.0");
    assert!(broken.is_empty(), "{broken:?}");
    let file = rpm.prepare(&name(), b"tasks|1.0.0").unwrap();
    assert_eq!(file.holds().unwrap().0, name());
    assert!(file.operand().is_some());
    drop(file);
    assert_eq!(waiting(), 0);
}
