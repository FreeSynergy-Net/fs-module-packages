//! The tool of the kind and what the kind leaves to the fail-closed defaults of the trait.
//!
//! Pattern: Specification rows - the two lists of the proof are constants of the kind; the real proof either names a `dnf` or refuses.
//! Written with AI help (Claude Sonnet 5.5).
use std::path::{Path, PathBuf};

use fs_module_packages_system::{OsRefusalKind, PackageSystem as _};

use crate::test_kit::{Bench, name};
use crate::tool;

#[test]
fn the_tool_lists_are_constants_of_this_kind() {
    let anchors = tool::tools().unwrap();
    assert_eq!(anchors.len(), 1);
    assert_eq!(anchors[0].path(), Path::new("/usr/bin"));
    assert_eq!(
        tool::elevatable(),
        [
            PathBuf::from("/usr/bin/dnf5"),
            PathBuf::from("/usr/bin/dnf-3")
        ]
    );
    // the link `/usr/bin/dnf` is never named: the proof refuses a link
    assert!(tool::DNF.iter().all(|path| *path != "/usr/bin/dnf"));
}

#[test]
fn the_real_proof_of_dnf_either_names_a_dnf_or_refuses_as_cannot_prove() {
    match tool::prove() {
        Ok(proved) => assert!(tool::DNF.iter().any(|p| proved.path() == Path::new(p))),
        Err(refused) => assert_eq!(refused.kind(), OsRefusalKind::CannotProve),
    }
}

#[test]
fn a_rpm_is_named_rpm_and_asks_for_the_remaining_questions_closed() {
    let bench = Bench::new();
    let rpm = bench.object.system();
    assert_eq!(
        fs_kernel_types::contract_name::CheckedName::as_str(rpm.name()),
        "rpm"
    );
    // what this kind does not say stays fail closed (the defaults of the trait)
    assert!(!rpm.at_work().settled());
    assert_eq!(rpm.kept(&name()).unwrap().len(), 0);
    assert_eq!(
        rpm.files(&name()).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
}
