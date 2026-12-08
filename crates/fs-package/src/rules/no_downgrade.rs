//! Pattern: Strategy – refuses a release that is not newer than what the system has.

use fs_kernel_catalogs::registry::Keyed;

use crate::{Gate, Ruling, Subject};

/// `no-downgrade`: with a [`Floor`](crate::Floor) on the machine only a release above it passes. Without one (a first
/// install, which the caller allows only on a name the system surely has nothing under) there is nothing to go below.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoDowngrade;

impl Keyed for NoDowngrade {
    fn key(&self) -> &'static str {
        "no-downgrade"
    }
}

impl Gate for NoDowngrade {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        match (&subject.machine.floor, subject.candidate) {
            (Some(floor), Some(candidate)) => floor.rule(&candidate.release.version),
            _ => Ruling::Pass,
        }
    }
}
