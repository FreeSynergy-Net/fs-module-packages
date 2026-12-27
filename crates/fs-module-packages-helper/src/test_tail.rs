//! Rows of the tail of the run: the staged file, its digest, the order the installer gets, and the reader that is reached only after the verifier.
//!
//! Pattern: Doubles at the ports (see `test_flow`) - the plan is read from text, the store and the installer record what they are asked.

use fs_core_install_plan::{InstallPlan, StagedName};
use fs_core_os::PlanId;

use crate::flow::{HelperRefusal, STAGED_LIMIT, place_staged};
use crate::test_flow::*;
use crate::{Outcome, PlanFiles, PlanStore, StoreRefused, run};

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
