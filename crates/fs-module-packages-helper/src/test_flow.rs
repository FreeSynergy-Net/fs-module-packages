//! Rows of the helper's run: the arguments, every refusal and its equal outward answer, and the tail (digest, order, installer).
//!
//! Pattern: Doubles at the ports - a recording store, installer and audit; the verifier is the REAL one over no keys (it refuses every
//! plan), because a `VerifiedPlan` can only be made by the door's verifier, so the rows of a held signature are the door's own.

use std::cell::RefCell;
use std::ffi::OsString;

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_os::{Fingerprint, Order, OsRefusal, PlanId};
use fs_core_time::Utc;
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_module_packages_plan::StagedName;
use sha2::{Digest as _, Sha256};

use crate::flow::{HelperRefusal, STAGED_LIMIT, place_staged};
use crate::{Audit, Installer, Outcome, PlanFiles, PlanStore, StoreRefused, run};

const ID: &str = "00112233445566778899aabbccddeeff";

#[derive(Default)]
struct Store {
    refuse: bool,
    staged: Vec<u8>,
    asked: RefCell<Vec<String>>,
}

impl PlanStore for Store {
    fn plan_files(&self, id: PlanId) -> Result<PlanFiles, StoreRefused> {
        self.asked
            .borrow_mut()
            .push(format!("plan {}", id.to_hex()));
        if self.refuse {
            return Err(StoreRefused);
        }
        Ok(PlanFiles {
            plan: b"format = \"fs-install-plan/1\"\n".to_vec(),
            signature: vec![0; 8],
        })
    }

    fn staged_file(&self, name: &StagedName, limit: u64) -> Result<Vec<u8>, StoreRefused> {
        self.asked
            .borrow_mut()
            .push(format!("staged {} {limit}", name.as_str()));
        if self.refuse {
            return Err(StoreRefused);
        }
        Ok(self.staged.clone())
    }
}

/// What an order held: name, version, bytes and signer.
type Placed = (String, String, Vec<u8>, String);

#[derive(Default)]
struct Recorder {
    placed: RefCell<Vec<Placed>>,
    refuse: bool,
}

impl Installer for Recorder {
    fn place(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        if self.refuse {
            return Err(OsRefusal::forbidden("no"));
        }
        self.placed.borrow_mut().push((
            order.name().as_str().to_owned(),
            format!("{:?}", order.version()),
            order.staged().bytes().to_vec(),
            format!("{:?}", order.staged().signer()),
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

fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

fn nobody() -> KeyPlanVerifier {
    KeyPlanVerifier::new(TrustedKeys::empty(), std::time::Duration::ZERO)
}

fn now() -> Utc {
    Utc::from_millis(1_800_000_000_000)
}

fn signer() -> Fingerprint {
    Fingerprint::parse(&"ab".repeat(20)).expect("a fingerprint")
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn go(words: &[&str], store: &Store, installer: &Recorder) -> (Outcome, Vec<String>) {
    let notes = Notes::default();
    let outcome = run(&args(words), now(), store, &nobody(), installer, &notes);
    (outcome, notes.0.into_inner())
}

#[test]
fn only_one_plan_id_is_an_argument_and_nothing_is_read_for_anything_else() {
    for words in [
        &[][..],
        &[ID, "extra"][..],
        &["--help"][..],
        &["-y"][..],
        &["0011"][..],
        &["00112233445566778899AABBCCDDEEFF"][..],
        &["../etc/passwd"][..],
    ] {
        let store = Store::default();
        let installer = Recorder::default();
        let (outcome, notes) = go(words, &store, &installer);
        assert_eq!(outcome, Outcome::Refused, "{words:?}");
        assert_eq!(notes, ["refused: Arguments"], "{words:?}");
        assert!(
            store.asked.borrow().is_empty(),
            "{words:?} touched the store"
        );
        assert!(installer.placed.borrow().is_empty());
    }
}

#[test]
fn a_store_that_refuses_ends_the_run_before_any_install() {
    let store = Store {
        refuse: true,
        ..Store::default()
    };
    let installer = Recorder::default();
    let (outcome, notes) = go(&[ID], &store, &installer);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes, ["refused: Store"]);
    assert_eq!(*store.asked.borrow(), [format!("plan {ID}")]);
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn a_plan_no_pinned_key_signed_is_refused_and_never_installs() {
    let store = Store::default();
    let installer = Recorder::default();
    let (outcome, notes) = go(&[ID], &store, &installer);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes, ["refused: Verify"]);
    assert_eq!(
        store.asked.borrow().len(),
        1,
        "the staged file is not read before the plan holds"
    );
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn every_refusal_gives_the_same_exit_code_and_the_same_words_outward() {
    let outcomes: Vec<Outcome> = [&[][..], &[ID][..]]
        .iter()
        .map(|words| go(words, &Store::default(), &Recorder::default()).0)
        .collect();
    assert!(outcomes.iter().all(|o| *o == Outcome::Refused));
    assert_eq!(Outcome::Refused.exit_code(), 1);
    assert_eq!(Outcome::Installed.exit_code(), 0);
    assert_eq!(Outcome::Refused.words(), "the install is refused");
}

fn tail(
    bytes_in_store: &[u8],
    digest_of_plan: [u8; 32],
    installer: &Recorder,
) -> (Result<(), HelperRefusal>, Vec<String>) {
    let store = Store {
        staged: bytes_in_store.to_vec(),
        ..Store::default()
    };
    let name = PackageName::parse("tasks").expect("a name");
    let version = Version::parse("1.2.3").expect("a version");
    let staged = StagedName::parse("tasks-1.2.3.rpm").expect("a name");
    let result = place_staged(
        &name,
        &version,
        &staged,
        &digest_of_plan,
        signer(),
        &store,
        installer,
    );
    let asked = store.asked.into_inner();
    (result, asked)
}

#[test]
fn the_staged_file_of_the_plans_digest_is_placed_with_exactly_its_bytes_and_the_signer() {
    let installer = Recorder::default();
    let (result, asked) = tail(b"package bytes", digest(b"package bytes"), &installer);
    assert_eq!(result, Ok(()));
    assert_eq!(asked, [format!("staged tasks-1.2.3.rpm {STAGED_LIMIT}")]);
    let placed = installer.placed.borrow();
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].0, "tasks");
    assert_eq!(placed[0].2, b"package bytes");
    assert_eq!(placed[0].3, format!("{:?}", signer()));
}

#[test]
fn a_staged_file_that_is_not_the_one_the_plan_names_is_never_placed() {
    // the mutant a swap would be: the person replaces the staged file after the plan was signed
    let installer = Recorder::default();
    let (result, _) = tail(b"another file", digest(b"package bytes"), &installer);
    assert_eq!(result, Err(HelperRefusal::Digest));
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn a_refusal_of_the_package_system_is_a_refusal_of_the_run() {
    let installer = Recorder {
        refuse: true,
        ..Recorder::default()
    };
    let (result, _) = tail(b"package bytes", digest(b"package bytes"), &installer);
    assert_eq!(result, Err(HelperRefusal::Install));
}
