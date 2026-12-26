//! The pinned key: a run starts only while the rpm db trusts it, and never names a key for dnf to import.
//!
//! Pattern: Test Fixture - the old rows of `Rpm::sealed_trusting`, now the one way an `Rpm` is made. Written with AI help (Claude Sonnet 5.5).
use fs_module_packages_system::Fingerprint;

use crate::flags::KEY_GUARDS;
use crate::test_kit::{Bench, PIN};

#[test]
fn a_fresh_rpm_db_without_the_pinned_key_refuses_and_runs_nothing() {
    let bench = Bench::new();
    bench.set(|s| {
        s.keys = "4f50a6114cd5c6976a7f1179655a4b02f577861e Fedora (45) <fedora-45-primary@fedoraproject.org> public key\n".into();
    });
    assert_eq!(bench.place("tasks|1.0.0"), Err("key-missing".into()));
    // no root run at all: a run never imports a key
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn a_key_named_only_inside_a_line_or_an_empty_db_refuses() {
    let bench = Bench::new();
    // the key must be the FIRST word of a line, never a word of the name
    bench.set(|s| s.keys = format!("other {PIN}\n{}\n", PIN.replace('1', "2")));
    assert_eq!(bench.place("tasks|1.0.0"), Err("key-missing".into()));
    bench.set(|s| s.keys = String::new());
    assert_eq!(bench.place("tasks|1.0.0"), Err("key-missing".into()));
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn the_pinned_key_in_the_rpm_db_lets_the_run_go() {
    let bench = Bench::new();
    bench.set(|s| {
        s.keys = format!(
            "4f50a6114cd5c6976a7f1179655a4b02f577861e Fedora (45)\n{PIN} FreeSynergy Release\n"
        );
    });
    assert_eq!(bench.place("tasks|1.0.0"), Ok(()));
    assert_eq!(bench.as_root().len(), 1);
}

#[test]
fn a_run_never_names_a_key_for_dnf_to_import() {
    let bench = Bench::new();
    assert_eq!(bench.place("tasks|1.0.0"), Ok(()));
    let args = &bench.as_root()[0].args;
    for guard in KEY_GUARDS {
        assert!(args.iter().any(|a| a == guard), "{guard}");
    }
    assert!(args.iter().any(|a| a == "--setopt=*.gpgkey="));
    assert!(args.iter().any(|a| a == "--setopt=*.gpgcheck=1"));
    assert!(args.iter().any(|a| a == "--setopt=localpkg_gpgcheck=1"));
}

#[test]
fn a_pin_must_be_a_full_lower_case_fingerprint() {
    assert!(Fingerprint::parse(PIN).is_some());
    assert!(Fingerprint::parse("16a4a3ee").is_none());
    assert!(Fingerprint::parse(&PIN.to_uppercase()).is_none());
    assert!(Fingerprint::parse(&PIN.replace('1', "z")).is_none());
}
