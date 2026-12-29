//! The tool of the kind and what the kind leaves to the fail-closed defaults of the trait.
//!
//! Pattern: Specification rows - the candidates are constants of the kind; the judgement either names a `dnf` or refuses.
//! Written with AI help (Claude Sonnet 5.5).
use std::path::Path;

use fs_core_os::{AwayReason, OsRefusalKind, PackageSystem as _, away};

use crate::test_kit::{Bench, made_up, name};
use crate::tool;

#[test]
fn the_candidates_are_constants_of_this_kind() {
    assert_eq!(tool::DNF, ["/usr/bin/dnf5", "/usr/bin/dnf-3"]);
    // the link `/usr/bin/dnf` is never named: the judgement refuses a link
    assert!(tool::DNF.iter().all(|path| *path != "/usr/bin/dnf"));
}

#[test]
fn the_first_judged_candidate_is_the_tool() {
    let judged = tool::prove(made_up).unwrap();
    assert_eq!(judged.identity().path(), Path::new(tool::DNF[0]));
}

#[test]
fn a_node_that_judges_no_candidate_refuses_as_cannot_prove() {
    let refused = tool::prove(|_| away(AwayReason::UnknownDistro)).unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::CannotProve);
}

#[test]
fn a_rpm_is_named_rpm_and_asks_for_the_remaining_questions_closed() {
    let bench = Bench::new();
    let rpm = bench.object.system();
    assert_eq!(rpm.name().as_str(), "rpm");
    // what this kind does not say stays fail closed (the defaults of the trait)
    assert!(!rpm.at_work().settled());
    assert_eq!(rpm.kept(&name()).unwrap().len(), 0);
    assert_eq!(
        rpm.files(&name()).unwrap_err().kind(),
        OsRefusalKind::CannotProve
    );
}
