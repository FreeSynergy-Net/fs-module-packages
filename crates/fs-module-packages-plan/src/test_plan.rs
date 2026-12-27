//! Rows of the plan reader: the one good plan, and each way a plan is refused, with the one equal answer outward.
//!
//! Pattern: Table of cases - each row changes ONE thing of the good text and names the reason the audit would read.

use fs_core_os::PlanId;
use fs_core_value::CheckedName as _;
use sha2::{Digest as _, Sha256};

use crate::{InstallPlan, PlanRefusalReason, PlanRefused, StagedDigest, StagedName};

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The id the good plan has: its content address.
fn id() -> PlanId {
    PlanId::of_plan(good().as_bytes())
}

fn good() -> String {
    format!(
        "format = \"fs-install-plan/1\"\npackage = \"tasks\"\nversion = \"1.2.3\"\nsystem = \"rpm\"\ndigest = \"{DIGEST}\"\nstaged = \"tasks-1.2.3.rpm\"\n"
    )
}

/// The refusal of a plan whose id is the content address of ITS OWN bytes (so the row tests the one thing it changed).
fn refused(text: &str) -> PlanRefused {
    InstallPlan::from_text(text, PlanId::of_plan(text.as_bytes())).expect_err("the plan is refused")
}

fn changed(from: &str, to: &str) -> String {
    let text = good();
    assert!(
        text.contains(from),
        "the row changes something that is there"
    );
    text.replacen(from, to, 1)
}

#[test]
fn the_good_plan_reads_into_typed_values() {
    let plan = InstallPlan::from_text(&good(), id()).expect("a plan");
    assert_eq!(plan.id(), id());
    assert_eq!(plan.package().as_str(), "tasks");
    assert_eq!(plan.system().as_str(), "rpm");
    assert_eq!(plan.staged().as_str(), "tasks-1.2.3.rpm");
    assert_eq!(plan.digest().as_bytes()[0], 0x01);
    assert_eq!(plan.digest().as_bytes()[31], 0xef);
}

#[test]
fn a_key_that_is_not_in_the_format_is_refused_whatever_it_says() {
    for extra in [
        "args = [\"--nogpgcheck\"]\n",
        "command = \"rm -rf /\"\n",
        "flags = \"\"\n",
    ] {
        let text = format!("{}{extra}", good());
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::NotThisFormat,
            "{extra}"
        );
    }
}

#[test]
fn a_missing_a_duplicate_and_a_wrongly_typed_key_are_refused() {
    let missing = good().replace("staged = \"tasks-1.2.3.rpm\"\n", "");
    let duplicate = format!("{}package = \"other\"\n", good());
    let typed = changed("package = \"tasks\"", "package = 7");
    for text in [missing, duplicate, typed] {
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::NotThisFormat
        );
    }
}

#[test]
fn the_format_key_must_come_first_and_name_this_format() {
    let moved = format!(
        "package = \"tasks\"\n{}",
        good().replacen("package = \"tasks\"\n", "", 1)
    );
    let other = changed("fs-install-plan/1", "fs-install-plan/2");
    for text in [moved, other] {
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::NotThisFormat
        );
    }
}

#[test]
fn a_plan_whose_content_address_is_another_id_is_refused() {
    // a valid plan under the id of another plan, and a plan changed by one byte after its id was named
    let other = PlanId::of_plan(b"another plan");
    let changed_byte = good().replacen("tasks-1.2.3.rpm", "tasks-1.2.4.rpm", 1);
    for (text, id) in [(good(), other), (changed_byte, id())] {
        let refusal = InstallPlan::from_text(&text, id).expect_err("refused");
        assert_eq!(refusal.audit_reason(), PlanRefusalReason::WrongPlanId);
    }
}

#[test]
fn the_id_of_a_plan_is_the_domain_separated_sha256_of_its_exact_bytes() {
    let plan = good();
    assert_eq!(PlanId::of_plan(plan.as_bytes()), id());
    assert_eq!(PlanId::of_plan(plan.as_bytes()).to_hex().len(), 64);
    // one more byte, another id
    assert_ne!(PlanId::of_plan(format!("{plan} ").as_bytes()), id());
    // the domain word: the digest of the bare bytes is NOT the id
    let bare: [u8; 32] = Sha256::digest(plan.as_bytes()).into();
    assert_ne!(
        PlanId::of_plan(plan.as_bytes()).to_hex(),
        format!("{}", fs_core_value::Digest::from_bytes(bare))
    );
}

#[test]
fn a_package_that_is_a_path_an_option_or_a_file_is_refused() {
    for package in ["../etc/passwd", "-y", "tasks.rpm", ""] {
        let text = changed("package = \"tasks\"", &format!("package = \"{package}\""));
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::BadPackage,
            "{package}"
        );
    }
}

#[test]
fn a_version_that_is_not_a_version_is_refused() {
    let text = changed("version = \"1.2.3\"", "version = \"1.2.3; reboot\"");
    assert_eq!(refused(&text).audit_reason(), PlanRefusalReason::BadVersion);
}

#[test]
fn only_rpm_has_a_plan() {
    for system in ["deb", "own-files", "dnf", ""] {
        let text = changed("system = \"rpm\"", &format!("system = \"{system}\""));
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::BadSystem,
            "{system}"
        );
    }
}

#[test]
fn a_digest_is_exactly_64_lowercase_hex_digits() {
    for digest in [
        &DIGEST[1..],
        &format!("{DIGEST}0"),
        &DIGEST.to_uppercase(),
        &"g".repeat(64),
    ] {
        let text = changed(DIGEST, digest);
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::BadDigest,
            "{digest}"
        );
    }
    assert!(StagedDigest::from_hex(DIGEST).is_some());
}

#[test]
fn a_staged_name_is_a_file_name_never_a_path() {
    for name in [
        "/etc/shadow",
        "a/b.rpm",
        "../x.rpm",
        ".hidden",
        "-x.rpm",
        "Tasks.rpm",
        "",
    ] {
        let text = changed(
            "staged = \"tasks-1.2.3.rpm\"",
            &format!("staged = \"{name}\""),
        );
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::BadStagedName,
            "{name}"
        );
        assert!(StagedName::parse(name).is_none());
    }
}

#[test]
fn every_refusal_gives_the_same_words_outward() {
    let texts = [
        changed("fs-install-plan/1", "other"),
        changed("package = \"tasks\"", "package = \"-y\""),
        changed("system = \"rpm\"", "system = \"deb\""),
        changed(DIGEST, "00"),
    ];
    let words: Vec<String> = texts
        .iter()
        .map(|text| {
            let refusal = refused(text);
            format!("{refusal} | {refusal:?}")
        })
        .collect();
    assert!(words.windows(2).all(|pair| pair[0] == pair[1]), "{words:?}");
}

fn draft() -> crate::PlanDraft {
    use fs_core_os::PackageSystemName;
    use fs_core_value::{PackageName, Version};
    crate::PlanDraft::new(
        PackageName::parse("tasks").expect("a name"),
        Version::parse("1.2.3").expect("a version"),
        PackageSystemName::parse("rpm").expect("a name"),
        StagedDigest::from_hex(DIGEST).expect("a digest"),
        StagedName::parse("tasks-1.2.3.rpm").expect("a name"),
    )
}

#[test]
fn the_writer_renders_exactly_the_text_the_reader_takes_and_names_the_id_of_its_bytes() {
    let made = draft().render().expect("a plan");
    assert_eq!(made.bytes(), good().as_bytes());
    assert_eq!(made.id(), id());
    let read = InstallPlan::from_text(std::str::from_utf8(made.bytes()).unwrap(), made.id())
        .expect("the reader takes it");
    assert_eq!(read.id(), made.id());
}

#[test]
fn the_writer_refuses_a_package_system_the_helper_does_not_install_with() {
    use fs_core_os::PackageSystemName;
    for system in ["deb", "own-files"] {
        let other = crate::PlanDraft::new(
            fs_core_value::PackageName::parse("tasks").unwrap(),
            fs_core_value::Version::parse("1.2.3").unwrap(),
            PackageSystemName::parse(system).unwrap(),
            StagedDigest::from_hex(DIGEST).unwrap(),
            StagedName::parse("tasks-1.2.3.rpm").unwrap(),
        );
        assert!(other.render().is_err(), "{system}");
    }
}

#[test]
fn another_value_is_another_text_and_another_id() {
    let a = draft().render().unwrap();
    let other = crate::PlanDraft::new(
        fs_core_value::PackageName::parse("tasks").unwrap(),
        fs_core_value::Version::parse("1.2.4").unwrap(),
        fs_core_os::PackageSystemName::parse("rpm").unwrap(),
        StagedDigest::from_hex(DIGEST).unwrap(),
        StagedName::parse("tasks-1.2.3.rpm").unwrap(),
    )
    .render()
    .unwrap();
    assert_ne!(a.bytes(), other.bytes());
    assert_ne!(a.id(), other.id());
}
