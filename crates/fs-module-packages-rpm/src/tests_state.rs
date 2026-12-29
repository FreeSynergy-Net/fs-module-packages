//! Every answer of `rpm -q` that must not be read as "not installed".
//!
//! Pattern: Test Double - the rows of `state` on this kind (the contract rows of the old kit are written here). Written with AI help (Claude Sonnet 5.5).
use fs_core_os::{Fingerprint, PackageSystem as _, Presence};
use fs_lib_system_program::fake::Fake;
use fs_lib_system_program::{Ended, NotStarted};

use crate::Rpm;
use crate::test_kit::{Bench, PIN, made_up, name};

/// How a broken system answers, given the sentence it also wrote.
type Broken = fn(&str) -> Result<Ended, NotStarted>;

#[test]
fn an_answer_that_names_no_single_version_is_unknown_or_refused() {
    let bench = Bench::new();
    let state = || bench.object.system().state(&name());
    for out in ["tasks|1.0.0\ntasks|2.0.0\n", "tasks|\n", "tasks|26.11_6\n"] {
        bench.set(|s| s.query = Some((0, out.into())));
        assert_eq!(state().unwrap(), Presence::Unknown, "{out:?}");
    }
    for (code, out) in [
        (0, "other|1.0.0\n"),
        (0, "tasks|1.0.0\nnoise\n"),
        (0, ""),
        // exit code 1 without the sentence of rpm, or about another name
        (1, ""),
        (1, "package other is not installed\n"),
    ] {
        bench.set(|s| s.query = Some((code, out.into())));
        assert!(state().is_err(), "{code} {out:?}");
    }
    // the test commander writes "boom" to standard error: a warning, not an error
    bench.set(|s| s.query = Some((1, "package tasks is not installed\n".into())));
    assert_eq!(state().unwrap(), Presence::Absent);
    bench.set(|s| s.query = Some((0, "tasks|1.0.0\n".into())));
    assert_eq!(state().unwrap(), Presence::present("1.0.0"));
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn a_reported_error_or_a_program_that_cannot_start_is_never_absent() {
    let sentence = "package tasks is not installed\n";
    let broken: [Broken; 3] = [
        |out| {
            Ok(Ended::new(
                Some(1),
                out,
                "error: cannot open Packages database",
            ))
        },
        |out| Ok(Ended::new(None, out, "")),
        |_| Err(NotStarted("/usr/bin/rpm: not there".into())),
    ];
    for answer in broken {
        let fake = Fake::new(move |_, _| answer(sentence));
        let pin = Fingerprint::parse(PIN).unwrap();
        let rpm = Rpm::with_commander(std::path::Path::new("unused"), pin, made_up, Box::new(fake));
        assert!(rpm.state(&name()).is_err());
    }
}
