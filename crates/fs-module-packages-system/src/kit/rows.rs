//! The conformance rows every package kind runs over its own pretended system: K14 (a prepared file leaves nothing behind) and K15
//! (what a system does not override fails closed).
//!
//! Pattern: Conformance suite - one function per row; a row returns the broken rules as words, empty means conformant. Ported from
//! the rows of fs-kernel-os 0.10.0 (the numbers are the ones of its kit). Written with AI help (Claude Opus 5.5).
use crate::{OsRefusal, OsRefusalKind, PackageName, PackageSystem, Privilege, RootRun, Version};

/// K14: a file that waits is removed when the value is dropped: between `prepare` and the end of the value something is on disk,
/// afterwards nothing. `leftover` counts what the system keeps for waiting files (the fixture knows how).
#[must_use]
pub fn check_prepared_drop(
    system: &dyn PackageSystem,
    leftover: &dyn Fn() -> usize,
    name: &PackageName,
    bytes: &[u8],
) -> Vec<&'static str> {
    let mut broken = Vec::new();
    let before = leftover();
    match system.prepare(name, bytes) {
        Ok(waiting) => {
            if leftover() <= before {
                broken.push("K14 a prepared file waits somewhere until it is dropped");
            }
            drop(waiting);
        }
        Err(_) => broken.push("K14 the fixture's system prepares a file"),
    }
    if leftover() != before {
        broken.push("K14 a dropped prepared file leaves nothing behind");
    }
    broken
}

/// K15: what a package system does not override fails closed: it keeps no older version, a downgrade is `Unsupported`, and nothing
/// is tidied. A kind that keeps versions overrides all of them.
#[must_use]
pub fn check_switching_defaults(
    system: &dyn PackageSystem,
    name: &PackageName,
    privilege: &dyn Privilege,
) -> Vec<&'static str> {
    let mut broken = Vec::new();
    if system.kept(name) != Ok(Vec::new()) {
        broken.push("K15 a system that keeps nothing says it keeps no version");
    }
    let to = Version::new(0, 0, 1);
    let refused = system.downgrade(name, &to, RootRun::new(privilege));
    if refused.as_ref().err().map(OsRefusal::kind) != Some(OsRefusalKind::Unsupported) {
        broken.push("K15 a downgrade of a system that keeps nothing is unsupported, never done");
    }
    if system.settle(name, &to).is_err() {
        broken.push("K15 a system with nothing to tidy settles without error");
    }
    broken
}
