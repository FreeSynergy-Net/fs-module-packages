//! Rows of the plan reader: the one good plan, and each way a plan is refused, with the one equal answer outward.
//!
//! Pattern: Table of cases - each row changes ONE thing of the good text and names the reason the audit would read.

use fs_core_os::PlanId;
use fs_core_value::CheckedName as _;

use crate::{InstallPlan, PlanRefusalReason, PlanRefused, StagedDigest, StagedName};

const ID: &str = "00112233445566778899aabbccddeeff";
const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn id() -> PlanId {
    PlanId::from_hex(ID).expect("32 hex digits")
}

fn good() -> String {
    format!(
        "format = \"fs-install-plan/1\"\nplan_id = \"{ID}\"\npackage = \"tasks\"\nversion = \"1.2.3\"\nsystem = \"rpm\"\ndigest = \"{DIGEST}\"\nstaged = \"tasks-1.2.3.rpm\"\n"
    )
}

fn refused(text: &str) -> PlanRefused {
    InstallPlan::from_text(text, id()).expect_err("the plan is refused")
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
        "plan_id = \"{ID}\"\n{}",
        good().replacen(&format!("plan_id = \"{ID}\"\n"), "", 1)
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
fn another_plan_id_than_the_verified_one_is_refused() {
    let other = changed(ID, "ffeeddccbbaa99887766554433221100");
    let upper = changed(ID, "00112233445566778899AABBCCDDEEFF");
    let short = changed(ID, "0011");
    for text in [other, upper, short] {
        assert_eq!(
            refused(&text).audit_reason(),
            PlanRefusalReason::WrongPlanId
        );
    }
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
        changed(ID, "ffeeddccbbaa99887766554433221100"),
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
