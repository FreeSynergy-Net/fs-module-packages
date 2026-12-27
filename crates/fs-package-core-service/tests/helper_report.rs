//! Rows of the report path: an install by plan runs the elevated helper and writes the installed record ONLY when the helper ended with
//! exit 0 AND the package system names exactly the planned version; every other end is a typed refusal with no record.
//!
//! FAKED: the runner, the presence check and the trusted-tool judgement are scripted doubles (feature `dev-fakes`); the handler, the
//! plan writer, the plan files and the door are real. The real runner is tried against `true` and `false`.
//!
//! Pattern: Conformance rows – one outcome of the helper per row, the record counted by a spy.

#![cfg(unix)]

mod support;

use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_core_door_client::Verified;
use fs_core_os::{PlanId, Presence};
use fs_package_core_service::helper::{
    Exit, HELPER_PATH, HelperFinish, HelperRunner as _, NotRun, SpawnRunner, SystemElevation,
};
use fs_package_core_service::helper_fakes::{FixedElevation, ScriptedPresence, ScriptedRunner};
use fs_package_core_service::jobs::State;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer_fake::ApproveAtOnce;
use fs_package_core_service::plan_writer::PlanWriter;
use fs_package_core_service::record::{InstalledFacts, RecordPort, RecordRefused};
use support::{Epoch, Fixed, code, exchange_with, installer, offer_of, output, tar_of, word};

struct Count(Arc<AtomicUsize>);

impl RecordPort for Count {
    fn installed(&self, _: &Verified, _: &InstalledFacts<'_>) -> Result<(), RecordRefused> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn fixed() -> Fixed {
    let bytes = tar_of(&[("bin/prog", "one")]);
    Fixed {
        offer: offer_of("clock", None, &bytes, None),
        bytes,
    }
}

struct Ran {
    seen: support::Seen,
    records: usize,
    argvs: Vec<Vec<OsString>>,
    runtime: tempfile::TempDir,
}

fn run(elevation: FixedElevation, end: Result<Exit, NotRun>, presence: Presence) -> Ran {
    use std::os::unix::fs::PermissionsExt as _;
    let runtime = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let plans = PlanWriter::new(
        Box::new(ApproveAtOnce),
        Box::new(PlanPlace::below(runtime.path()).unwrap()),
    );
    let runner = ScriptedRunner::ending(end);
    let calls = Arc::clone(&runner.calls);
    let records = Arc::new(AtomicUsize::new(0));
    let helper = HelperFinish::new(
        Box::new(elevation),
        Box::new(runner),
        Box::new(ScriptedPresence(presence)),
    );
    let seen = exchange_with(
        installer(fixed(), tree.path()).with_plans(plans),
        Box::new(Count(Arc::clone(&records))),
        Some(helper),
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    let argvs: Vec<Vec<OsString>> = calls.lock().unwrap().clone();
    Ran {
        seen,
        records: records.load(Ordering::SeqCst),
        argvs,
        runtime,
    }
}

fn failed(ran: &Ran, word: &'static str) {
    assert_eq!(code(ran.seen.answers[0].as_ref()), word);
    assert_eq!(ran.seen.handler.jobs().all()[0].state, State::Refused(word));
    assert_eq!(ran.records, 0, "a failed install writes no record");
}

fn present(version: &str) -> Presence {
    Presence::present(version)
}

#[test]
fn exit_zero_and_the_planned_version_present_writes_one_record_and_ends_done() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Success),
        present("1.0.0"),
    );
    let text = output(ran.seen.answers[0].as_ref()).unwrap();
    assert_eq!(text, "installed clock 1.0.0");
    assert_eq!(ran.seen.handler.jobs().all()[0].state, State::Done);
    assert_eq!(ran.records, 1);
}

#[test]
fn the_runner_gets_exactly_the_three_items_of_the_prompt() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Success),
        present("1.0.0"),
    );
    // the plan id is the id of the signed plan file the writer put in the person's place
    let folder = ran.runtime.path().join("freesynergy/install-plans");
    let plan = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .unwrap();
    let id = PlanId::of_plan(&std::fs::read(&plan).unwrap()).to_hex();
    assert_eq!(id.len(), 64);
    assert_eq!(plan.file_stem().unwrap().to_str().unwrap(), id);
    assert_eq!(
        ran.argvs,
        vec![vec![
            OsString::from("/usr/bin/pkexec"),
            OsString::from(HELPER_PATH),
            OsString::from(id),
        ]]
    );
}

#[test]
fn exit_one_fails_and_writes_no_record() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Failure),
        present("1.0.0"),
    );
    failed(&ran, "helper-refused");
}

#[test]
fn exit_zero_with_the_package_absent_fails_and_writes_no_record() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Success),
        Presence::Absent,
    );
    failed(&ran, "presence-absent");
}

#[test]
fn exit_zero_with_the_presence_unknown_fails_and_writes_no_record() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Success),
        Presence::Unknown,
    );
    failed(&ran, "presence-unknown");
}

#[test]
fn exit_zero_with_another_version_present_fails_and_writes_no_record() {
    let ran = run(
        FixedElevation::trusted(),
        Ok(Exit::Success),
        present("1.0.1"),
    );
    failed(&ran, "presence-other-version");
}

#[test]
fn an_unknown_distro_fails_with_its_word_and_the_helper_never_runs() {
    let ran = run(
        FixedElevation::away("unknown-distro"),
        Ok(Exit::Success),
        present("1.0.0"),
    );
    failed(&ran, "helper-not-trusted");
    assert!(ran.argvs.is_empty(), "the helper must not run");
    let refusal = ran.seen.answers[0].as_ref().unwrap();
    let fs_core_command::CommandAnswer::Refused(refusal) = refusal else {
        panic!("not a refusal");
    };
    assert_eq!(refusal.detail.as_deref(), Some("unknown-distro"));
}

#[test]
fn a_spawn_failure_fails_and_writes_no_record() {
    let ran = run(
        FixedElevation::trusted(),
        Err(NotRun {
            code: "spawn-failed",
        }),
        present("1.0.0"),
    );
    failed(&ran, "helper-not-run");
}

#[test]
fn the_real_runner_reports_exit_zero_exit_one_and_no_start() {
    let argv = |path: &str| vec![OsString::from(path)];
    assert_eq!(SpawnRunner.run(&argv("/usr/bin/true")), Ok(Exit::Success));
    assert_eq!(SpawnRunner.run(&argv("/usr/bin/false")), Ok(Exit::Failure));
    assert_eq!(
        SpawnRunner.run(&argv("/nonexistent/helper")),
        Err(NotRun {
            code: "spawn-failed"
        })
    );
    assert_eq!(SpawnRunner.run(&[]), Err(NotRun { code: "empty-argv" }));
}

#[test]
fn the_real_elevation_refuses_where_the_helper_is_not_installed() {
    use fs_package_core_service::helper::Elevation as _;
    if Path::new(HELPER_PATH).exists() {
        return;
    }
    let id = PlanId::of_plan(b"plan");
    let no = SystemElevation.argv(id).unwrap_err();
    assert!(!no.word.is_empty());
}
