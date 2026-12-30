//! Rows of the installed record: after an install that held, the record of the package is written into the object host AS the person
//! who asked (the stamp of the call passes through; no machine writer exists), once per install; a refused install writes nothing; a
//! keeper that fails turns the install into the refusal `record-not-written` and leaves the placed files in place, said openly.
//!
//! FAKED: the object host runs IN this process over memory (no socket, no door in front of it); the person's stamp is a real one of a
//! real minter and client, the signature is the accept-all double, the offer is a fixed one.
//!
//! Pattern: Conformance rows – a real keeper for the record, a failing and a counting double for the two edges.

#![cfg(unix)]

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_door_client::Verified;
use fs_package_core_service::host_records::HostRecords;
use fs_package_core_service::jobs::State;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer_fake::ApproveAtOnce;
use fs_package_core_service::plan_writer::PlanWriter;
use fs_package_core_service::record::{InstalledFacts, KIND, RecordPort, RecordRefused};
use fs_package_core_service::record_host::{SHEET, open_host, system_millis};
use support::{Epoch, Fixed, code, exchange, installer, offer_of, output, tar_of, word};

fn fixed() -> Fixed {
    let bytes = tar_of(&[("bin/prog", "one")]);
    Fixed {
        offer: offer_of("clock", None, &bytes, None),
        bytes,
    }
}

/// A host in a runtime of its own, as the keeper of the rows; its store is a file in a folder below the target folder of the build.
fn host() -> (Arc<fs_core_objects_host::ObjectHost>, HostRecords) {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let store = folder.path().join("records.db");
    // the folder lives as long as the process: the rows end with it and the target folder is cleaned by the build
    let store = store.to_str().unwrap().to_owned();
    std::mem::forget(folder);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let host = runtime.block_on(open_host(&store, SHEET)).unwrap();
    (
        Arc::clone(&host),
        HostRecords::new(host, Arc::new(runtime), system_millis),
    )
}

/// The records of the kind as the person of `call` sees them: name and fields.
fn listed(
    host: &fs_core_objects_host::ObjectHost,
    call: &Verified,
) -> Vec<(String, Vec<(String, String)>)> {
    let reader = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    reader
        .block_on(host.list(KIND, call, None, 100))
        .unwrap()
        .records
        .into_iter()
        .map(|row| (row.name, row.values))
        .collect()
}

fn value<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, text)| text.as_str())
}

/// Counts the calls and says no (or passes on to a keeper).
struct Spy {
    calls: Arc<AtomicUsize>,
    says: Mutex<Option<RecordRefused>>,
}

impl RecordPort for Spy {
    fn installed(&self, _: &Verified, _: &InstalledFacts<'_>) -> Result<(), RecordRefused> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.says.lock().unwrap().clone().map_or(Ok(()), Err)
    }
}

fn run(records: Box<dyn RecordPort>, bodies: &[Vec<u8>]) -> (support::Seen, tempfile::TempDir) {
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let seen = exchange(
        installer(fixed(), tree.path()),
        records,
        Epoch::Heard,
        true,
        bodies,
    );
    (seen, tree)
}

#[test]
fn an_install_writes_one_record_as_the_person_who_asked() {
    let (host, keeper) = host();
    let (seen, _tree) = run(Box::new(keeper), &[word(&[("offer", "clock")])]);
    assert_eq!(
        output(seen.answers[0].as_ref()).as_deref(),
        Some("installed clock 1.0.0")
    );
    // the person who asked sees the record (an owner-only kind: the record is theirs, written with their stamp)
    let records = listed(&host, seen.again.as_ref().unwrap());
    assert_eq!(records.len(), 1);
    let (name, fields) = &records[0];
    assert_eq!(name, "clock");
    assert_eq!(value(fields, "installed"), Some("1"));
    assert_eq!(value(fields, "version"), Some("1.0.0"));
    assert_eq!(value(fields, "generation"), Some("1"));
    assert_eq!(value(fields, "kind"), Some("own-files"));
    // the line the case runner reads
    println!(
        "record name={name} installed={} version={} generation={}",
        value(fields, "installed").unwrap_or("-"),
        value(fields, "version").unwrap_or("-"),
        value(fields, "generation").unwrap_or("-"),
    );
}

#[test]
fn a_second_install_renews_the_record_one_generation_higher() {
    let (host, keeper) = host();
    let bodies = [word(&[("offer", "clock")]), word(&[("offer", "clock")])];
    let (seen, _tree) = run(Box::new(keeper), &bodies);
    assert!(output(seen.answers[1].as_ref()).is_some());
    let records = listed(&host, seen.again.as_ref().unwrap());
    assert_eq!(records.len(), 1);
    assert_eq!(value(&records[0].1, "generation"), Some("2"));
}

#[test]
fn a_refused_install_writes_nothing() {
    let calls = Arc::new(AtomicUsize::new(0));
    let spy = Spy {
        calls: Arc::clone(&calls),
        says: Mutex::new(None),
    };
    let (seen, _tree) = run(Box::new(spy), &[word(&[("offer", "other")])]);
    assert_eq!(code(seen.answers[0].as_ref()), "not-offered");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    // and the real keeper holds nothing either
    let (host, keeper) = host();
    let (seen, _tree) = run(Box::new(keeper), &[word(&[("offer", "other")])]);
    assert_eq!(listed(&host, seen.again.as_ref().unwrap()).len(), 0);
}

#[test]
fn a_keeper_that_fails_turns_the_install_into_record_not_written() {
    let calls = Arc::new(AtomicUsize::new(0));
    let spy = Spy {
        calls: Arc::clone(&calls),
        says: Mutex::new(Some(RecordRefused {
            code: "unavailable".to_owned(),
        })),
    };
    let (seen, tree) = run(Box::new(spy), &[word(&[("offer", "clock")])]);
    assert_eq!(code(seen.answers[0].as_ref()), "record-not-written");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // what is left, said openly: the files stay placed; the job says the record was not written
    assert!(tree.path().join("current/clock/bin/prog").exists());
    assert_eq!(
        seen.handler.jobs().all()[0].state,
        State::Refused("record-not-written")
    );
}

/// One install by plan through the handler: the plan writer signs at once and writes below a private runtime folder.
fn run_by_plan(records: Box<dyn RecordPort>) -> (support::Seen, tempfile::TempDir) {
    use std::os::unix::fs::PermissionsExt as _;
    let runtime = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let plans = PlanWriter::new(
        Box::new(ApproveAtOnce),
        Box::new(PlanPlace::below(runtime.path()).unwrap()),
        Box::new(fs_package_core_service::plan_context_fake::FixedContext),
    );
    let seen = exchange(
        installer(fixed(), tree.path()).with_plans(plans),
        records,
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    (seen, tree)
}

#[test]
fn an_install_by_plan_leaves_no_installed_record() {
    let calls = Arc::new(AtomicUsize::new(0));
    let spy = Spy {
        calls: Arc::clone(&calls),
        says: Mutex::new(None),
    };
    let (seen, _tree) = run_by_plan(Box::new(spy));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    // and the real keeper holds nothing either
    let (host, keeper) = host();
    let (seen_real, _tree) = run_by_plan(Box::new(keeper));
    assert_eq!(listed(&host, seen_real.again.as_ref().unwrap()).len(), 0);
    assert!(output(seen.answers[0].as_ref()).is_some());
}

#[test]
fn the_job_of_an_install_by_plan_is_planned_not_done() {
    let (seen, tree) = run_by_plan(Box::new(Spy {
        calls: Arc::default(),
        says: Mutex::new(None),
    }));
    assert_eq!(seen.handler.jobs().all()[0].state, State::Planned);
    let text = output(seen.answers[0].as_ref()).unwrap();
    assert!(text.starts_with("planned clock 1.0.0 plan "), "{text}");
    // nothing is placed: the helper installs from the plan
    assert!(!tree.path().join("current/clock").exists());
}
