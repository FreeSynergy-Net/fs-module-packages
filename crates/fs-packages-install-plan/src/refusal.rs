//! The one answer of a refused plan.
//!
//! Pattern: Equal outward answer - whatever is wrong with a plan, the person and the caller see the same words; the reason is for the
//! audit log only, so a refusal is no oracle about what a plan file held.

use std::fmt;

/// What was wrong, for the audit log only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlanRefusalReason {
    /// The bytes are no text, miss the `format` key first, name another format, or do not fit the closed keys (an unknown, a missing,
    /// a duplicate or a wrongly typed key).
    NotThisFormat,
    /// The `plan_id` of the file is not the id of the verified plan.
    WrongPlanId,
    /// The package name is no plain package name.
    BadPackage,
    /// The version is no version.
    BadVersion,
    /// The package system is no name, or not one the helper installs with (only `rpm` so far).
    BadSystem,
    /// The source is no repository id.
    BadSource,
    /// The digest is not 64 lowercase hex digits.
    BadDigest,
    /// The staged name is no plain file name.
    BadStagedName,
}

/// The plan is refused. Its text is the same for every reason.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PlanRefused(PlanRefusalReason);

impl PlanRefused {
    pub(crate) const fn because(reason: PlanRefusalReason) -> Self {
        Self(reason)
    }

    /// Why, for the audit log; never shown to the person or sent to the caller.
    #[must_use]
    pub const fn audit_reason(&self) -> PlanRefusalReason {
        self.0
    }
}

impl fmt::Display for PlanRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the install plan is refused")
    }
}

impl fmt::Debug for PlanRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlanRefused")
    }
}

impl std::error::Error for PlanRefused {}
