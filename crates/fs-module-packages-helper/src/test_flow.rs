//! Rows of the helper's run: the arguments, every refusal and its equal outward answer, and the tail (digest, order, installer).
//!
//! Pattern: Doubles at the ports - a recording store, installer and audit; the verifier is the REAL one over no keys (it refuses every
//! plan), because a `VerifiedPlan` can only be made by the door's verifier, so the rows of a held signature are the door's own.

use std::cell::RefCell;
use std::ffi::OsString;

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_install_plan::StagedName;
use fs_core_os::{Fingerprint, Order, OsRefusal, PlanId};
use fs_core_time::Utc;
use fs_core_value::CheckedName as _;
use sha2::{Digest as _, Sha256};

use crate::{Audit, Installer, Outcome, PlanFiles, PlanStore, StoreRefused, run};

pub(crate) const PLAN: &[u8] = b"format = \"fs-install-plan/1\"\n";

/// The id the stored plan has: its content address, the argument the prompt would carry.
pub(crate) fn id_hex() -> String {
    PlanId::of_plan(PLAN).to_hex()
}

pub(crate) const PERSON: u32 = 1000;

#[derive(Default)]
pub(crate) struct Store {
    pub(crate) refuse: bool,
    pub(crate) staged: Vec<u8>,
    pub(crate) asked: RefCell<Vec<String>>,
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
pub(crate) type Placed = (String, String, Vec<u8>, String, String);

#[derive(Default)]
pub(crate) struct Recorder {
    pub(crate) placed: RefCell<Vec<Placed>>,
    pub(crate) refuse: bool,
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
pub(crate) struct Notes(pub(crate) RefCell<Vec<String>>);

impl Audit for Notes {
    fn note(&self, line: &str) {
        self.0.borrow_mut().push(line.to_owned());
    }
}

pub(crate) fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

pub(crate) fn nobody() -> KeyPlanVerifier {
    KeyPlanVerifier::new(TrustedKeys::empty(), std::time::Duration::ZERO)
}

pub(crate) fn now() -> Utc {
    Utc::from_millis(1_800_000_000_000)
}

pub(crate) fn signer() -> Fingerprint {
    Fingerprint::parse(&"ab".repeat(20)).expect("a fingerprint")
}

pub(crate) fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub(crate) fn go(words: &[&str], store: &Store, installer: &Recorder) -> (Outcome, Vec<String>) {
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
pub(crate) fn line(plan: &str, step: &str) -> String {
    format!("uid={PERSON} plan={plan} package=- version=- digest=- signer=- result=refused:{step}")
}

#[test]
pub(crate) fn only_one_plan_id_of_64_lowercase_hex_digits_is_an_argument_and_nothing_is_read_for_anything_else()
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
pub(crate) fn a_store_that_refuses_ends_the_run_before_any_install() {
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
pub(crate) fn a_plan_under_another_id_than_its_content_address_is_refused_before_the_signature_is_looked_at()
 {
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
pub(crate) fn a_changed_byte_gives_another_id_and_a_refusal() {
    assert_ne!(
        PlanId::of_plan(PLAN),
        PlanId::of_plan(b"format = \"fs-install-plan/1\" \n")
    );
    let mut changed = PLAN.to_vec();
    changed[0] ^= 1;
    assert_ne!(PlanId::of_plan(&changed), PlanId::of_plan(PLAN));
}

#[test]
pub(crate) fn a_plan_no_pinned_key_signed_is_refused_and_never_installs() {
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
pub(crate) fn every_refusal_gives_the_same_exit_code_and_the_same_words_outward() {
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
