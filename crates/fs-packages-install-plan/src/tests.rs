//! Rows of the writer: what it renders is what the one reader takes, another plan is another text and id, a plan the reader refuses is
//! never rendered.
//!
//! Pattern: Round trip - the plan is rendered, and the same bytes are read back by the core reader.

use std::time::Duration;

use fs_core_os::{InstallPlan, PlanId, PlanNonce, PlanStep, PlanSystem, StagedName, UserId};
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName as _, Digest, PackageName, Version};

use crate::render;

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn plan(version: &str) -> InstallPlan {
    let step = PlanStep::Install {
        system: PlanSystem::Rpm,
        name: PackageName::parse("tasks").expect("a name"),
        version: Version::parse(version).expect("a version"),
        digest: Digest::parse(DIGEST).expect("a digest"),
        size: 4096,
        staged: StagedName::parse("tasks-1.2.3.rpm").expect("a name"),
    };
    InstallPlan::new(
        PlanNonce::from_hex("00112233445566778899aabbccddeeff").expect("a nonce"),
        UserId::from_unix_uid(1000),
        BootId::parse("0123456789abcdef0123456789abcdef").expect("a boot"),
        Ticks::since_boot(Duration::from_secs(600)),
        vec![step],
    )
    .expect("a plan")
}

#[test]
fn the_writer_renders_bytes_the_one_reader_takes_back_as_the_same_plan_under_their_id() {
    let made = render(&plan("1.2.3")).expect("rendered");
    assert_eq!(
        InstallPlan::parse(made.bytes()).expect("read"),
        plan("1.2.3")
    );
    assert_eq!(made.id(), PlanId::of_plan(made.bytes()));
    assert!(
        made.bytes()
            .starts_with(b"format = \"fs-install-plan/2\"\n")
    );
}

#[test]
fn another_plan_is_another_text_and_another_id() {
    let a = render(&plan("1.2.3")).expect("a");
    let b = render(&plan("1.2.4")).expect("b");
    assert_ne!(a.bytes(), b.bytes());
    assert_ne!(a.id(), b.id());
}
