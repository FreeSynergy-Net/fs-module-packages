//! The pair the DOOR makes, end to end: the real plan key signs the exact plan bytes after a person approved (the kit of the door), the door
//! places `<id>.toml` and `<id>.sig`, and the helper reads that pair, proves it with the pinned key, and installs; one flipped byte of the
//! plan or of the signature is refused.
//!
//! Pattern: Black box on `run` with the real `KeyPlanVerifier` over the key the door pinned; doubles only at the two ports that touch the
//! machine (the plan place, read from the pair in memory, and the package system).
#![cfg(all(target_os = "linux", fs_core_os_fake))]

use std::cell::RefCell;
use std::ffi::OsString;
use std::time::Duration;

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_door_wiring_kit::signed_pair;
use fs_core_install_plan::{PlanDraft, StagedDigest, StagedName};
use fs_core_os::{Order, OsRefusal, PackageSystemName, PlanId, RepoId};
use fs_core_time::Utc;
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_module_packages_helper::{
    Audit, Installer, Outcome, PlanFiles, PlanStore, StoreRefused, run,
};
use sha2::{Digest as _, Sha256};

const PACKAGE: &[u8] = b"package bytes of the door row";

fn plan_bytes() -> Vec<u8> {
    let digest: String = Sha256::digest(PACKAGE)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    PlanDraft::new(
        PackageName::parse("tasks").expect("a name"),
        Version::parse("1.2.3").expect("a version"),
        PackageSystemName::parse("rpm").expect("a name"),
        RepoId::parse("fedora").expect("a source"),
        StagedDigest::from_hex(&digest).expect("a digest"),
        StagedName::parse("tasks-1.2.3.rpm").expect("a name"),
    )
    .render()
    .expect("a plan")
    .bytes()
    .to_vec()
}

struct Place {
    plan: Vec<u8>,
    signature: Vec<u8>,
}

impl PlanStore for Place {
    fn plan_files(&self, _id: PlanId) -> Result<PlanFiles, StoreRefused> {
        Ok(PlanFiles {
            plan: self.plan.clone(),
            signature: self.signature.clone(),
        })
    }

    fn staged_file(&self, _name: &StagedName, _limit: u64) -> Result<Vec<u8>, StoreRefused> {
        Ok(PACKAGE.to_vec())
    }
}

#[derive(Default)]
struct Recorder(RefCell<Vec<String>>);

impl Installer for Recorder {
    fn place(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        self.0.borrow_mut().push(order.name().as_str().to_owned());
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

fn go(id: PlanId, keys_text: &str, place: &Place) -> (Outcome, Vec<String>, Vec<String>) {
    let keys = TrustedKeys::from_text_for_kit(keys_text).expect("the pin the door made");
    let verifier = KeyPlanVerifier::new(keys, Duration::ZERO);
    let installer = Recorder::default();
    let notes = Notes::default();
    let outcome = run(
        &[OsString::from(id.to_hex())],
        1000,
        Utc::from_millis(1_800_000_000_000),
        place,
        &verifier,
        &installer,
        &notes,
    );
    (outcome, installer.0.into_inner(), notes.0.into_inner())
}

#[test]
fn the_pair_the_door_placed_is_installed_and_one_flipped_byte_is_refused() {
    let plan = plan_bytes();
    let pair = signed_pair(&plan).expect("the door signs and places a plan of the one format");
    assert_eq!(pair.id, PlanId::of_plan(&plan), "the door names the id itself, over the exact bytes");
    assert_eq!(pair.plan_file, plan, "the placed file is exactly the writer's bytes");

    let good = Place {
        plan: pair.plan_file.clone(),
        signature: pair.signature.clone(),
    };
    let (outcome, placed, notes) = go(pair.id, &pair.trusted_keys_text, &good);
    assert_eq!(outcome, Outcome::Installed, "{notes:?}");
    assert_eq!(placed, ["tasks".to_owned()]);

    let mut plan_flipped = pair.plan_file.clone();
    let last = plan_flipped.len() - 1;
    plan_flipped[last] ^= 1;
    let bad_plan = Place {
        plan: plan_flipped,
        signature: pair.signature.clone(),
    };
    let (outcome, placed, _) = go(pair.id, &pair.trusted_keys_text, &bad_plan);
    assert_eq!((outcome, placed.len()), (Outcome::Refused, 0));

    let mut signature_flipped = pair.signature.clone();
    let middle = signature_flipped.len() / 2;
    signature_flipped[middle] ^= 1;
    let bad_signature = Place {
        plan: pair.plan_file.clone(),
        signature: signature_flipped,
    };
    let (outcome, placed, _) = go(pair.id, &pair.trusted_keys_text, &bad_signature);
    assert_eq!((outcome, placed.len()), (Outcome::Refused, 0));
}
