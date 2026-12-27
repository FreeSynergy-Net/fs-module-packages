//! Rows of the helper's run: the arguments, every refusal and its equal outward answer, and the tail (digest, order, installer).
//!
//! Pattern: Doubles at the ports - a recording store, installer and audit; the verifier is the REAL one over no keys (it refuses every
//! plan), because a `VerifiedPlan` can only be made by the door's verifier, so the rows of a held signature are the door's own.

use std::cell::RefCell;
use std::ffi::OsString;

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_install_plan::{InstallPlan, StagedName};
use fs_core_os::{Fingerprint, Order, OsRefusal, PlanId};
use fs_core_time::Utc;
use fs_core_value::CheckedName as _;
use sha2::{Digest as _, Sha256};

use crate::flow::{HelperRefusal, STAGED_LIMIT, place_staged};
use crate::{Audit, Installer, Outcome, PlanFiles, PlanStore, StoreRefused, run};

const PLAN: &[u8] = b"format = \"fs-install-plan/1\"\n";

/// The id the stored plan has: its content address, the argument the prompt would carry.
fn id_hex() -> String {
    PlanId::of_plan(PLAN).to_hex()
}

const PERSON: u32 = 1000;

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
            plan: PLAN.to_vec(),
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

/// What an order held: name, version, bytes, signer and source.
type Placed = (String, String, Vec<u8>, String, String);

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
            order.source().to_owned(),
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
    let outcome = run(
        &args(words),
        PERSON,
        now(),
        store,
        &nobody(),
        installer,
        &notes,
    );
    (outcome, notes.0.into_inner())
}

/// The audit line of a refusal: who asked, which plan, how far the run got, and why it stopped.
fn line(plan: &str, step: &str) -> String {
    format!("uid={PERSON} plan={plan} package=- version=- digest=- signer=- result=refused:{step}")
}

#[test]
fn only_one_plan_id_of_64_lowercase_hex_digits_is_an_argument_and_nothing_is_read_for_anything_else()
 {
    let id = id_hex();
    let short = &id[..32];
    let upper = id.to_uppercase();
    let long = format!("{id}0");
    let owned: Vec<Vec<&str>> = vec![
        vec![],
        vec![&id, "extra"],
        vec!["--help"],
        vec!["-y"],
        vec!["0011"],
        vec![short],
        vec![&upper],
        vec![&long],
        vec!["../etc/passwd"],
    ];
    for words in owned {
        let store = Store::default();
        let installer = Recorder::default();
        let (outcome, notes) = go(&words, &store, &installer);
        assert_eq!(outcome, Outcome::Refused, "{words:?}");
        assert_eq!(notes, [line("-", "Arguments")], "{words:?}");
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
    let (outcome, notes) = go(&[&id_hex()], &store, &installer);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes, [line(&id_hex(), "Store")]);
    assert_eq!(*store.asked.borrow(), [format!("plan {}", id_hex())]);
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn a_plan_under_another_id_than_its_content_address_is_refused_before_the_signature_is_looked_at() {
    // a valid-looking id that is not the digest of the stored bytes: the plan was changed after the prompt named it, or it is another plan's
    let other = PlanId::of_plan(b"another plan").to_hex();
    let store = Store::default();
    let installer = Recorder::default();
    let (outcome, notes) = go(&[&other], &store, &installer);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes, [line(&other, "Content")]);
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn a_changed_byte_gives_another_id_and_a_refusal() {
    assert_ne!(
        PlanId::of_plan(PLAN),
        PlanId::of_plan(b"format = \"fs-install-plan/1\" \n")
    );
    let mut changed = PLAN.to_vec();
    changed[0] ^= 1;
    assert_ne!(PlanId::of_plan(&changed), PlanId::of_plan(PLAN));
}

#[test]
fn a_plan_no_pinned_key_signed_is_refused_and_never_installs() {
    let store = Store::default();
    let installer = Recorder::default();
    let (outcome, notes) = go(&[&id_hex()], &store, &installer);
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes, [line(&id_hex(), "Verify")]);
    assert_eq!(
        store.asked.borrow().len(),
        1,
        "the staged file is not read before the plan holds"
    );
    assert!(installer.placed.borrow().is_empty());
}

#[test]
fn every_refusal_gives_the_same_exit_code_and_the_same_words_outward() {
    let other = PlanId::of_plan(b"another plan").to_hex();
    let outcomes: Vec<Outcome> = [vec![], vec![id_hex()], vec![other]]
        .iter()
        .map(|words| {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            go(&words, &Store::default(), &Recorder::default()).0
        })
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
    let hex = fs_core_value::Digest::from_bytes(digest_of_plan).to_string();
    let text = format!(
        "format = \"fs-install-plan/1\"\npackage = \"tasks\"\nversion = \"1.2.3\"\nsystem = \"rpm\"\nsource = \"fedora\"\ndigest = \"{hex}\"\nstaged = \"tasks-1.2.3.rpm\"\n"
    );
    let plan =
        InstallPlan::read(PlanId::of_plan(text.as_bytes()), text.as_bytes()).expect("a plan");
    let result = place_staged(&plan, signer(), &store, installer);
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
    assert_eq!(
        placed[0].4, "fedora",
        "the source of the plan reaches the order"
    );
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

struct Unsigned(Vec<u8>);
impl PlanStore for Unsigned {
    fn plan_files(&self, _id: PlanId) -> Result<PlanFiles, StoreRefused> {
        Ok(PlanFiles {
            plan: self.0.clone(),
            signature: vec![0; 8],
        })
    }
    fn staged_file(&self, _name: &StagedName, _limit: u64) -> Result<Vec<u8>, StoreRefused> {
        panic!("the staged file is never read before the plan holds");
    }
}

#[test]
fn the_plan_is_read_only_after_the_verifier_holds_a_plan_that_would_read_is_still_refused_unsigned()
{
    // the stored plan is a well-formed plan under its own content address: the reader would take it, but no key signed it, so the run
    // stops at the verifier (`Verify`) and never reaches the reader (`Plan`) or the staged file
    let text = "format = \"fs-install-plan/1\"\npackage = \"tasks\"\nversion = \"1.2.3\"\nsystem = \"rpm\"\nsource = \"fedora\"\ndigest = \"0000000000000000000000000000000000000000000000000000000000000000\"\nstaged = \"tasks-1.2.3.rpm\"\n";
    let plan = text.as_bytes().to_vec();
    let id = PlanId::of_plan(&plan).to_hex();
    assert!(InstallPlan::read(PlanId::of_plan(&plan), &plan).is_ok());
    let installer = Recorder::default();
    let notes = Notes::default();
    let outcome = run(
        &args(&[&id]),
        PERSON,
        now(),
        &Unsigned(plan),
        &nobody(),
        &installer,
        &notes,
    );
    assert_eq!(outcome, Outcome::Refused);
    assert_eq!(notes.0.into_inner(), [line(&id, "Verify")]);
    assert!(installer.placed.borrow().is_empty());
}
