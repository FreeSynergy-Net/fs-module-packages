//! Rows of an install WITH its closure, through the real `OpenPGP` operator and the plan writer: a program with two requirements is ONE
//! plan of three steps; one member that is not signed by a trusted key or whose bytes are not the ones its offer names ends the
//! install with no plan file at all; the people closure (named like the catalog's offers, the starter cycle included) is ONE plan; a
//! closure over the steps of one plan is refused; a closure of more than one member never goes without a plan.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fs_core_os::{InstallPlan, MAX_STEPS, PlanStep};
use fs_core_value::Digest;
use fs_operator_signature_openpgp::OpenPgpSignature;
use fs_operator_signature_openpgp::testkeys::SignedSecretKey;
use fs_package::SignatureChecks;
use fs_package_core_service::installer::Installer;
use fs_package_core_service::outcome::{Installed, Refused};
use fs_package_core_service::plan_context_fake::FixedContext;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer_fake::ApproveAtOnce;
use fs_package_core_service::plan_writer::PlanWriter;
use fs_package_core_service::trusted_keys_fixed::FixedTrustedKeys;
use support::offers::Offers;
use support::{a_call, installer_with, keys};

/// A runtime folder of the person (0700) with the place of the plans below it, and the place itself.
struct Rig {
    runtime: tempfile::TempDir,
    tree: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let runtime = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        Self { runtime, tree }
    }

    fn plans(&self) -> PathBuf {
        self.runtime.path().join("freesynergy/install-plans")
    }

    /// The installer over `offers` with the real operator, `release` as the one trusted key, by plan when `by_plan`.
    fn installer(&self, offers: Offers, release: &SignedSecretKey, by_plan: bool) -> Installer {
        let mut checks = SignatureChecks::new();
        checks.register(Box::new(OpenPgpSignature)).unwrap();
        let trusted = FixedTrustedKeys(vec![keys::record(release)]);
        let installer = installer_with(
            Box::new(offers),
            self.tree.path(),
            Arc::new(checks),
            Box::new(trusted),
        );
        if !by_plan {
            return installer;
        }
        installer.with_plans(PlanWriter::new(
            Box::new(ApproveAtOnce),
            Box::new(PlanPlace::below(self.runtime.path()).unwrap()),
            Box::new(FixedContext),
        ))
    }

    fn install(
        &self,
        offers: Offers,
        release: &SignedSecretKey,
        root: &str,
    ) -> Result<Installed, Refused> {
        self.installer(offers, release, true)
            .install(&a_call(), root)
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

/// The plan of an install as the one reader of the core reads it.
fn plan_of(rig: &Rig, installed: &Installed) -> InstallPlan {
    let id = installed.plan.unwrap();
    InstallPlan::parse(&std::fs::read(rig.plans().join(format!("{}.toml", id.to_hex()))).unwrap())
        .unwrap()
}

/// `name` of every install step, in plan order.
fn step_names(plan: &InstallPlan) -> Vec<String> {
    plan.steps()
        .iter()
        .map(|step| match step {
            PlanStep::Install { name, .. } => name.to_string(),
            other => panic!("only install steps: {other:?}"),
        })
        .collect()
}

#[test]
fn a_program_with_two_requirements_is_one_plan_of_three_steps() {
    let rig = Rig::new();
    let key = keys::fresh("release");
    let offers = Offers::default()
        .with("tasks", &["module-planning", "frontend-board"], &key, None)
        .with("module-planning", &[], &key, None)
        .with("frontend-board", &[], &key, None);
    let installed = rig.install(offers, &key, "tasks").unwrap();
    let plan = plan_of(&rig, &installed);
    assert_eq!(
        step_names(&plan),
        ["module-planning", "frontend-board", "tasks"]
    );
    assert_eq!(installed.root().package, "tasks");
    let members: Vec<&str> = installed
        .members
        .iter()
        .map(|m| m.package.as_str())
        .collect();
    assert_eq!(members, ["module-planning", "frontend-board", "tasks"]);
    // one staged file per member (named by its digest, its size in the step), ONE signature, ONE plan
    let id = installed.plan.unwrap().to_hex();
    let mut expected: Vec<String> = installed
        .members
        .iter()
        .map(|m| format!("{}.rpm", m.digest))
        .collect();
    expected.extend([format!("{id}.sig"), format!("{id}.toml")]);
    expected.sort();
    assert_eq!(names(&rig.plans()), expected);
    for (step, member) in plan.steps().iter().zip(&installed.members) {
        let PlanStep::Install {
            digest,
            size,
            staged,
            ..
        } = step
        else {
            panic!("install")
        };
        assert_eq!(digest.to_string(), member.digest);
        assert_eq!(staged.as_str(), format!("{}.rpm", member.digest));
        assert_eq!(
            *size,
            std::fs::metadata(rig.plans().join(staged.as_str()))
                .unwrap()
                .len()
        );
    }
}

#[test]
fn a_member_not_signed_by_a_trusted_key_ends_the_install_with_no_plan_file() {
    let rig = Rig::new();
    let (key, stranger) = (keys::fresh("release"), keys::fresh("stranger"));
    let offers = Offers::default()
        .with("tasks", &["module-planning", "frontend-board"], &key, None)
        .with("module-planning", &[], &key, None)
        .with("frontend-board", &[], &stranger, None);
    let no = rig.install(offers, &key, "tasks").unwrap_err();
    assert_eq!(
        (no.code, no.detail.as_deref()),
        ("not-signed", Some("frontend-board: signature-unknown-key"))
    );
    assert_eq!(names(&rig.plans()), Vec::<String>::new());
}

#[test]
fn a_member_whose_bytes_are_not_the_offered_ones_ends_the_install_with_no_plan_file() {
    let rig = Rig::new();
    let key = keys::fresh("release");
    let wrong = Digest::from_bytes([7; 32]);
    let offers = Offers::default()
        .with("tasks", &["module-planning"], &key, None)
        .with("module-planning", &[], &key, Some(wrong));
    let no = rig.install(offers, &key, "tasks").unwrap_err();
    assert_eq!(
        (no.code, no.detail.as_deref()),
        ("wrong-bytes", Some("module-planning"))
    );
    assert_eq!(names(&rig.plans()), Vec::<String>::new());
}

#[test]
fn the_people_closure_with_the_starter_cycle_is_one_plan() {
    let rig = Rig::new();
    let key = keys::fresh("release");
    let shared_folders = "fs-shared-folders";
    let offers = Offers::default()
        .with(
            "fs-people",
            &[
                "fs-module-person",
                "fs-frontend-people-people-manager",
                "fs-starter",
            ],
            &key,
            None,
        )
        .with(
            "fs-frontend-people-people-manager",
            &["fs-people", shared_folders],
            &key,
            None,
        )
        .with(
            "fs-module-person",
            &["fs-starter", shared_folders],
            &key,
            None,
        )
        .with(
            "fs-starter",
            &["fs-module-settings", shared_folders],
            &key,
            None,
        )
        .with(
            "fs-module-settings",
            &["fs-module-person", shared_folders],
            &key,
            None,
        )
        .with(shared_folders, &[], &key, None);
    let installed = rig.install(offers, &key, "fs-people").unwrap();
    assert_eq!(
        step_names(&plan_of(&rig, &installed)),
        [
            shared_folders,
            "fs-module-person",
            "fs-starter",
            "fs-module-settings",
            "fs-people",
            "fs-frontend-people-people-manager",
        ]
    );
    assert_eq!(installed.root().package, "fs-people");
    // six staged files, one signature, one plan
    assert_eq!(names(&rig.plans()).len(), 8);
}

#[test]
fn a_closure_over_the_steps_of_one_plan_is_refused_and_writes_nothing() {
    let rig = Rig::new();
    let key = keys::fresh("release");
    let ids: Vec<String> = (0..=MAX_STEPS).map(|n| format!("m{n:02}")).collect();
    let offers = ids
        .iter()
        .enumerate()
        .fold(Offers::default(), |offers, (n, id)| {
            let next: Vec<&str> = ids.get(n + 1).map(String::as_str).into_iter().collect();
            offers.with(id, &next, &key, None)
        });
    let no = rig.install(offers, &key, "m00").unwrap_err();
    assert_eq!((no.code, no.detail), ("closure-too-large", None));
    assert_eq!(names(&rig.plans()), Vec::<String>::new());
}

#[test]
fn a_missing_requirement_and_a_closure_without_plans_are_refused_by_name() {
    let rig = Rig::new();
    let key = keys::fresh("release");
    let missing = Offers::default().with("tasks", &["ghost"], &key, None);
    let no = rig.install(missing, &key, "tasks").unwrap_err();
    assert_eq!(
        (no.code, no.detail.as_deref()),
        ("requirement-not-offered", Some("tasks requires ghost"))
    );
    // more than one member is ONE transaction or nothing: never placed one by one
    let two = Offers::default()
        .with("tasks", &["module-planning"], &key, None)
        .with("module-planning", &[], &key, None);
    let no = rig
        .installer(two, &key, false)
        .install(&a_call(), "tasks")
        .unwrap_err();
    assert_eq!(no.code, "closure-needs-plan");
    assert!(!rig.tree.path().join("current").exists());
}
