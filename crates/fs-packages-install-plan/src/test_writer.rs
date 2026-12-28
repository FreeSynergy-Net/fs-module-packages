//! Rows of the writer: what it renders is what the reader takes, another value is another text and id, a package system the helper does not
//! install with is refused.
//!
//! Pattern: Round trip - the draft is rendered, and the same text is read back by the reader under the id the writer named.

use fs_core_value::CheckedName as _;

use crate::test_plan::{DIGEST, good, id};
use crate::{InstallPlan, StagedDigest, StagedName};
use fs_os_contract::RepoId;

fn draft() -> crate::PlanDraft {
    use fs_core_value::{PackageName, Version};
    use fs_os_contract::PackageSystemName;
    crate::PlanDraft::new(
        PackageName::parse("tasks").expect("a name"),
        Version::parse("1.2.3").expect("a version"),
        PackageSystemName::parse("rpm").expect("a name"),
        RepoId::parse("fedora").unwrap(),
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
    use fs_os_contract::PackageSystemName;
    for system in ["deb", "own-files"] {
        let other = crate::PlanDraft::new(
            fs_core_value::PackageName::parse("tasks").unwrap(),
            fs_core_value::Version::parse("1.2.3").unwrap(),
            PackageSystemName::parse(system).unwrap(),
            RepoId::parse("fedora").unwrap(),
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
        fs_os_contract::PackageSystemName::parse("rpm").unwrap(),
        RepoId::parse("fedora").unwrap(),
        StagedDigest::from_hex(DIGEST).unwrap(),
        StagedName::parse("tasks-1.2.3.rpm").unwrap(),
    )
    .render()
    .unwrap();
    assert_ne!(a.bytes(), other.bytes());
    assert_ne!(a.id(), other.id());
}
