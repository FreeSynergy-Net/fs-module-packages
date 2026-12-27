//! A really signed plan, end to end: the real verifier over a pinned key, the plan as the writer renders it, the staged file, the digest, and
//! the order that reaches the installer.
//!
//! Pattern: Black box on `run` with the real `KeyPlanVerifier` (the pinned key is made up for this row, fixtures made by the door's own
//! `GnuPG` script) and doubles only at the two ports that touch the machine: the plan place and the package system.
#![cfg(all(target_os = "linux", fs_core_os_fake))]

use std::cell::RefCell;
use std::ffi::OsString;
use std::time::Duration;

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_install_plan::{PlanDraft, RepoSource, StagedDigest, StagedName};
use fs_core_os::{Order, OsRefusal, PackageSystemName, PlanId};
use fs_core_time::Utc;
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_module_packages_helper::{
    Audit, Installer, Outcome, PlanFiles, PlanStore, StoreRefused, run,
};

const PLAN: &[u8] = include_bytes!("data/plan.bin");
const SIGNATURE_HEX: &str = include_str!("data/plan.sig.hex");
const KEY_HEX: &str = include_str!("data/key-p.pub.hex");
const FINGERPRINT: &str = include_str!("data/key-p.fingerprint");
const ID: &str = include_str!("data/plan.id");
const PACKAGE: &[u8] = b"package bytes";

/// What an order held: the name and the bytes of the staged file.
type Placed = (String, Vec<u8>);

fn unhex(text: &str) -> Vec<u8> {
    let text = text.trim();
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hex"))
        .collect()
}

struct Place {
    plan: Vec<u8>,
    staged: Vec<u8>,
}

impl PlanStore for Place {
    fn plan_files(&self, _id: PlanId) -> Result<PlanFiles, StoreRefused> {
        Ok(PlanFiles {
            plan: self.plan.clone(),
            signature: unhex(SIGNATURE_HEX),
        })
    }

    fn staged_file(&self, _name: &StagedName, _limit: u64) -> Result<Vec<u8>, StoreRefused> {
        Ok(self.staged.clone())
    }
}

#[derive(Default)]
struct Recorder(RefCell<Vec<Placed>>);

impl Installer for Recorder {
    fn place(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        self.0.borrow_mut().push((
            order.name().as_str().to_owned(),
            order.staged().bytes().to_vec(),
        ));
        Ok(())
    }
}

#[derive(Default)]
struct Notes(RefCell<Vec<String>>);

impl Audit for Notes {
    fn note(&self, line: &str) {
        self.0.borrow_mut().push(line.to_owned());
    }
}

fn verifier() -> KeyPlanVerifier {
    let keys = TrustedKeys::from_text_for_kit(&format!(
        "fs-signing-keys/1\nkey plan {} 0 - {}\n",
        FINGERPRINT.trim(),
        KEY_HEX.trim()
    ))
    .expect("the key file of the row");
    KeyPlanVerifier::new(keys, Duration::ZERO)
}

fn now() -> Utc {
    // inside the window of the made-up key (it never ends)
    Utc::from_millis(1_800_000_000_000)
}

fn go(id: &str, place: &Place) -> (Outcome, Vec<Placed>, Vec<String>) {
    let installer = Recorder::default();
    let notes = Notes::default();
    let outcome = run(
        &[OsString::from(id)],
        1000,
        now(),
        place,
        &verifier(),
        &installer,
        &notes,
    );
    (outcome, installer.0.into_inner(), notes.0.into_inner())
}

#[test]
fn the_writer_renders_exactly_the_plan_that_was_signed_and_names_its_id() {
    let plan = PlanDraft::new(
        PackageName::parse("tasks").expect("a name"),
        Version::parse("1.2.3").expect("a version"),
        PackageSystemName::parse("rpm").expect("a name"),
        RepoSource::parse("fedora").expect("a source"),
        StagedDigest::from_hex(&sha256_hex(PACKAGE)).expect("a digest"),
        StagedName::parse("tasks-1.2.3.rpm").expect("a name"),
    )
    .render()
    .expect("a plan");
    assert_eq!(plan.bytes(), PLAN);
    assert_eq!(plan.id().to_hex(), ID.trim());
    assert_eq!(plan.id(), PlanId::of_plan(PLAN));
}

#[test]
fn a_plan_signed_by_the_pinned_key_with_its_staged_file_is_installed() {
    let place = Place {
        plan: PLAN.to_vec(),
        staged: PACKAGE.to_vec(),
    };
    let (outcome, placed, notes) = go(ID.trim(), &place);
    assert_eq!(outcome, Outcome::Installed, "{notes:?}");
    assert_eq!(placed, [("tasks".to_owned(), PACKAGE.to_vec())]);
    assert!(notes[0].contains("result=installed"), "{notes:?}");
    assert!(
        notes[0].contains(&format!("signer={}", FINGERPRINT.trim())),
        "{notes:?}"
    );
}

#[test]
fn a_changed_byte_of_the_plan_is_refused_before_anything_is_read_or_installed() {
    let mut changed = PLAN.to_vec();
    changed[0] ^= 1;
    let place = Place {
        plan: changed,
        staged: PACKAGE.to_vec(),
    };
    let (outcome, placed, notes) = go(ID.trim(), &place);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(placed, Vec::<Placed>::new());
    assert!(notes[0].ends_with("refused:Content"), "{notes:?}");
}

#[test]
fn a_signed_plan_under_the_id_of_another_is_refused() {
    let other = PlanId::of_plan(b"another plan").to_hex();
    let place = Place {
        plan: PLAN.to_vec(),
        staged: PACKAGE.to_vec(),
    };
    let (outcome, placed, notes) = go(&other, &place);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(placed, Vec::<Placed>::new());
    assert!(notes[0].ends_with("refused:Content"), "{notes:?}");
}

#[test]
fn a_swapped_staged_file_is_never_installed_although_the_plan_holds() {
    let place = Place {
        plan: PLAN.to_vec(),
        staged: b"another package".to_vec(),
    };
    let (outcome, placed, notes) = go(ID.trim(), &place);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(placed, Vec::<Placed>::new());
    assert!(notes[0].ends_with("refused:Digest"), "{notes:?}");
}

#[test]
fn a_bad_signature_is_refused() {
    // the same bytes, a signature that is not over them: the plan of another name signed by the same key
    let place = Place {
        plan: PLAN.to_vec(),
        staged: PACKAGE.to_vec(),
    };
    let other_plan = include_bytes!("data/plan.bin").to_vec();
    assert_eq!(other_plan, PLAN);
    // flip one bit of the signature: the verifier must refuse and nothing is placed
    let mut signature = unhex(SIGNATURE_HEX);
    let last = signature.len() - 1;
    signature[last] ^= 1;
    let bad = Bad(place, signature);
    let installer = Recorder::default();
    let notes = Notes::default();
    let outcome = run(
        &[OsString::from(ID.trim())],
        1000,
        now(),
        &bad,
        &verifier(),
        &installer,
        &notes,
    );
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(*installer.0.borrow(), Vec::<Placed>::new());
    assert!(
        notes.0.borrow()[0].ends_with("refused:Verify"),
        "{:?}",
        notes.0.borrow()
    );
}

struct Bad(Place, Vec<u8>);
impl PlanStore for Bad {
    fn plan_files(&self, id: PlanId) -> Result<PlanFiles, StoreRefused> {
        let mut files = self.0.plan_files(id)?;
        files.signature.clone_from(&self.1);
        Ok(files)
    }
    fn staged_file(&self, name: &StagedName, limit: u64) -> Result<Vec<u8>, StoreRefused> {
        self.0.staged_file(name, limit)
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    fs_core_value::Digest::from_bytes(Sha256::digest(bytes).into()).to_string()
}
