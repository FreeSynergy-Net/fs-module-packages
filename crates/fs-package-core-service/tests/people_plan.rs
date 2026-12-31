//! The plan of the people install from the REAL released files: the installer of the service (gates, closure, the real `OpenPGP`
//! operator, the plan writer and the private place) over the six offers of the people closure, read from a folder of downloaded
//! releases. Writes ONE plan below `<runtime dir>/freesynergy/install-plans/` and prints its id and its members.
//!
//! Runs only when asked (`--ignored`), with `FS_PEOPLE_RELEASES` = the folder of the releases and `FS_PEOPLE_RUNTIME` = the runtime
//! folder of the person (made 0700 here); it also prints the ONE `dnf5 install` the plan maps to (the plan read back through the one
//! reader of the core). The folder holds one sub-folder per release with the rpm, its `.asc`
//! and the `SHA256SUMS.txt` of the release, `release-signing-key.asc` (the public release key) and the fixture
//! `fs-shared-folders-0.0.1-0.fixture.noarch.rpm` in any sub-folder.
//!
//! What is real and what is not (feature `dev-fakes`, a proof, not the service):
//! 1. REAL: the bytes, the digest each offer names (the line of the release's `SHA256SUMS.txt`), the detached signature, the release
//!    key, the operator, the gates, the closure, the plan writer and the place.
//! 2. The offers are written here: id, version and `requires` as the rpm files require each other (`rpm -qp --requires`; the catalog
//!    lists only part of it; the released files of these versions name the shared-folders package by its earlier name, their next releases
//!    require `fs-shared-folders`). No catalog is read.
//! 3. FIXTURE: `fs-shared-folders` is not offered by any release yet; the fixture rpm is measured from its own bytes and signed at
//!    this run by a GENERATED test key, which is trusted next to the release key for this run only.
//! 4. FAKE: the person approves at once (`ApproveAtOnce`) and the plan context is fixed (`FixedContext`).
//!
//! Pattern: Facade (proof) – the parts of the install put together once over real files.

#![cfg(unix)]

mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fs_core_os::{InstallPlan, PlanStep};
use fs_core_value::Digest;
use fs_object_public_key::PublicKey;
use fs_operator_signature_openpgp::OpenPgpSignature;
use fs_operator_signature_openpgp::testkeys;
use fs_package::view::{Name, Target};
use fs_package::{Gates, Kinds, Machine, SignatureChecks};
use fs_package_core_service::installer::Installer;
use fs_package_core_service::own_files::OwnFilesTarget;
use fs_package_core_service::plan_context_fake::FixedContext;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer_fake::ApproveAtOnce;
use fs_package_core_service::plan_writer::PlanWriter;
use fs_package_core_service::ports::{Signatures, SystemClock};
use fs_package_core_service::trusted_keys::{PURPOSE, TrustedKey};
use fs_package_core_service::trusted_keys_fixed::FixedTrustedKeys;
use pgp::composed::{Deserializable as _, SignedPublicKey};
use pgp::ser::Serialize as _;
use pgp::types::KeyDetails as _;
use support::offers::Offers;
use support::source::{digest_of, offer_at};

const SHARED_FOLDERS: &str = "fs-shared-folders";
const NOARCH: &str = "linux-gnu+noarch+rpm";
const X86: &str = "linux-gnu+x86_64+rpm";

/// The six offers: id, version, file, target, requires.
#[rustfmt::skip]
const MEMBERS: [(&str, &str, &str, &str, &[&str]); 6] = [
    ("fs-people", "0.0.20", "fs-people-0.0.20-1.noarch.rpm", NOARCH,
        &["fs-module-person", "fs-frontend-people-people-manager", "fs-starter", SHARED_FOLDERS]),
    ("fs-frontend-people-people-manager", "0.0.20", "fs-frontend-people-people-manager-0.0.20-1.noarch.rpm", NOARCH,
        &["fs-people", SHARED_FOLDERS]),
    ("fs-module-person", "0.9.1", "fs-module-person-0.9.1-1.x86_64.rpm", X86, &["fs-starter", SHARED_FOLDERS]),
    ("fs-starter", "0.15.11", "fs-starter-0.15.11-1.x86_64.rpm", X86, &["fs-module-settings", SHARED_FOLDERS]),
    ("fs-module-settings", "0.13.0", "fs-module-settings-0.13.0-1.x86_64.rpm", X86, &["fs-module-person", SHARED_FOLDERS]),
    (SHARED_FOLDERS, "0.0.1", "fs-shared-folders-0.0.1-0.fixture.noarch.rpm", NOARCH, &[]),
];

/// The path of `file` in any sub-folder of `folder`.
fn find(folder: &Path, file: &str) -> PathBuf {
    std::fs::read_dir(folder)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(file))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("{file} not found below {}", folder.display()))
}

/// The digest the release names for `path` (its line in `SHA256SUMS.txt` next to it).
fn published(path: &Path) -> Digest {
    let sums = std::fs::read_to_string(path.with_file_name("SHA256SUMS.txt")).unwrap();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap();
    let line = sums
        .lines()
        .find(|line| line.split_whitespace().nth(1) == Some(name))
        .unwrap_or_else(|| panic!("no line for {name}"));
    Digest::parse(line.split_whitespace().next().unwrap()).unwrap()
}

/// A trust record of `key` that holds at every time, for the purpose of a package release.
fn trust(key: &SignedPublicKey) -> TrustedKey {
    let fingerprint = format!("{:X}", key.fingerprint());
    let typed =
        PublicKey::new("openpgp", "ed25519", &fingerprint, key.to_bytes().unwrap()).unwrap();
    TrustedKey {
        key: typed,
        fingerprint,
        purpose: PURPOSE.to_owned(),
        valid_from: 0,
        valid_until: u64::MAX,
        revoked: false,
    }
}

/// Writes the plan of the people closure from the releases in `folder` below `runtime`; the path of the plan file.
fn run(folder: &Path, runtime: &Path) -> PathBuf {
    let armored = std::fs::read_to_string(folder.join("release-signing-key.asc")).unwrap();
    let (release_key, _) = SignedPublicKey::from_string(&armored).unwrap();
    let fixture_key = testkeys::key("people-plan-fixture-TEST-key");
    println!("trusted: release key {:X}", release_key.fingerprint());
    println!(
        "trusted: GENERATED test key {:X} (fixture only)",
        fixture_key.to_public_key().fingerprint()
    );
    let mut offers = Offers::default();
    for (id, version, file, target, requires) in MEMBERS {
        let path = find(folder, file);
        let bytes = std::fs::read(&path).unwrap();
        let (digest, signature) = if id == SHARED_FOLDERS {
            let signature = testkeys::sign(&fixture_key, &bytes, &[fs_package::PURPOSE]);
            (digest_of(&bytes), signature)
        } else {
            let asc = std::fs::read(path.with_file_name(format!("{file}.asc"))).unwrap();
            (published(&path), asc)
        };
        let offer = requires.iter().fold(
            offer_at(id, version, target, digest, bytes.len() as u64),
            |offer, wanted| offer.with_requirement(Name::new(wanted).unwrap()).unwrap(),
        );
        offers = offers.entry(offer, bytes, signature);
    }
    let mut checks = SignatureChecks::new();
    checks.register(Box::new(OpenPgpSignature)).unwrap();
    let checks = Arc::new(checks);
    let trusted = FixedTrustedKeys(vec![
        trust(&release_key),
        trust(&fixture_key.to_public_key()),
    ]);
    let machine = Machine::new([X86, NOARCH].map(|t| Target::parse(t).unwrap()).into());
    let tree = runtime.join("own-files-unused");
    std::fs::create_dir_all(&tree).unwrap();
    let plans = PlanWriter::new(
        Box::new(ApproveAtOnce),
        Box::new(PlanPlace::below(runtime).unwrap()),
        Box::new(FixedContext),
    );
    let installer = Installer::new(
        Gates::standard(Kinds::new(["program"], []), checks.clone()).unwrap(),
        machine,
        Box::new(offers),
        Signatures {
            checks,
            keys: Box::new(trusted),
            clock: Box::new(SystemClock),
        },
        Box::new(OwnFilesTarget::below(&tree).unwrap()),
        support::rig_owner(),
    )
    .with_plans(plans);
    let outcome = installer.install(&support::a_call(), "fs-people").unwrap();
    let id = outcome.plan.unwrap().to_hex();
    println!("plan {id}");
    for member in &outcome.members {
        println!(
            "member {} {} {}",
            member.package, member.version, member.digest
        );
    }
    runtime
        .join("freesynergy/install-plans")
        .join(format!("{id}.toml"))
}

#[test]
#[ignore = "needs the downloaded releases: FS_PEOPLE_RELEASES and FS_PEOPLE_RUNTIME"]
fn the_people_closure_of_the_real_releases_is_one_plan_and_one_command() {
    let folder = PathBuf::from(std::env::var("FS_PEOPLE_RELEASES").expect("FS_PEOPLE_RELEASES"));
    let runtime = PathBuf::from(std::env::var("FS_PEOPLE_RUNTIME").expect("FS_PEOPLE_RUNTIME"));
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
    let plan_file = run(&folder, &runtime);
    println!("plan file {}", plan_file.display());
    let plan = InstallPlan::parse(&std::fs::read(&plan_file).unwrap()).unwrap();
    let staged = plan_file.parent().unwrap();
    let files: Vec<String> = plan
        .steps()
        .iter()
        .filter_map(|step| match step {
            PlanStep::Install { staged: name, .. } => {
                Some(staged.join(name.as_str()).display().to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(files.len(), MEMBERS.len());
    println!("command dnf5 install -y -- {}", files.join(" "));
}
