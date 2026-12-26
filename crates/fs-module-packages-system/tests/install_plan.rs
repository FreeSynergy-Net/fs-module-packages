//! The plan of one install: its typed values and its refusals.
//!
//! Pattern: Contract test - the record the service writes and the helper reads; the staged file lies in a folder below the test
//! binary (the kit's bench folder), never below /tmp.

#![cfg(all(unix, feature = "kit"))]

use fs_kernel_signing::{Digest, SignatureKind};
use fs_kernel_types::CheckedName as _;
use fs_module_packages_system::kit::bench_folder;
use fs_module_packages_system::{
    Anchor, DetachedSignature, InstallPlan, PackageName, PackageSystemName, PrivatePath,
    SIGNATURE_MAX, Version,
};

fn staged_in(bench: &fs_module_packages_system::kit::Bench) -> PrivatePath {
    std::fs::create_dir_all(&bench.files).expect("folder");
    let place = Anchor::new(bench.files.clone()).expect("place");
    let file = bench.files.join("pkg.rpm");
    std::fs::write(&file, b"bytes").expect("file");
    PrivatePath::new(&place, &file).expect("private path")
}

fn plan(
    bench: &fs_module_packages_system::kit::Bench,
    system: &str,
    kind: &str,
) -> Result<InstallPlan, fs_module_packages_system::OsRefusal> {
    InstallPlan::new(
        PackageName::new("clock").expect("name"),
        Version::parse("1.2.3").expect("version"),
        PackageSystemName::parse(system).expect("system"),
        Digest::parse(&"b".repeat(64)).expect("digest"),
        staged_in(bench),
        DetachedSignature::new(vec![1, 2, 3]).expect("signature"),
        SignatureKind::new(kind).expect("kind"),
    )
}

#[test]
fn a_signature_has_between_one_byte_and_64_kib() {
    assert!(DetachedSignature::new(Vec::new()).is_err());
    assert!(DetachedSignature::new(vec![0; SIGNATURE_MAX]).is_ok());
    assert!(DetachedSignature::new(vec![0; SIGNATURE_MAX + 1]).is_err());
}

#[test]
fn a_signature_shows_only_its_length() {
    let s = DetachedSignature::new(vec![7; 12]).expect("signature");
    assert_eq!(format!("{s:?}"), "DetachedSignature(12 bytes)");
}

#[test]
fn a_signed_rpm_or_deb_package_has_a_plan_with_exactly_its_values() {
    for system in ["rpm", "deb"] {
        let bench = bench_folder("plan-ok-");
        let plan = plan(&bench, system, SignatureKind::OPENPGP_DETACHED).expect("a plan");
        assert_eq!(
            plan.digest(),
            &Digest::parse(&"b".repeat(64)).expect("digest")
        );
        assert_eq!(plan.signature().as_bytes(), &[1, 2, 3]);
        assert_eq!(plan.signature_kind().as_str(), "openpgp-detached");
        assert_eq!(plan.package().as_str(), "clock");
        assert_eq!(plan.system().as_str(), system);
    }
}

#[test]
fn an_unsigned_package_has_no_plan() {
    let bench = bench_folder("plan-unsigned-");
    assert!(plan(&bench, "rpm", SignatureKind::NONE).is_err());
}

#[test]
fn only_rpm_and_deb_take_the_root_path() {
    for system in ["own-files", "msi", "apk", "tar-gz"] {
        let bench = bench_folder("plan-system-");
        assert!(
            plan(&bench, system, SignatureKind::OPENPGP_DETACHED).is_err(),
            "{system} must be refused"
        );
    }
}
