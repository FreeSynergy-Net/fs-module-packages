//! The writer of the install plan: the package service's one step from typed values to the bytes the door signs.
//!
//! Pattern: Builder with a self-check. The ONE format, the ONE reader and every type of the plan live in `fs-core-os`
//! ([`fs_core_os::InstallPlan`], format word `fs-install-plan/2`); this crate owns none of them. It takes an [`InstallPlan`], renders its
//! canonical bytes, reads them back through [`InstallPlan::parse`] (a plan the helper would refuse is never written) and names the
//! [`PlanId`] of those bytes. The caller signs EXACTLY [`PlanBytes::bytes`] and names [`PlanBytes::id`] to the prompt; the bytes are never
//! edited or re-rendered after the id is named.

use fs_core_os::{InstallPlan, PlanId, PlanRefusal};

/// The bytes of a final plan and the id they have. Made only by [`render`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanBytes {
    bytes: Vec<u8>,
    id: PlanId,
}

impl PlanBytes {
    /// The exact bytes to hand to the door to sign, and to write under the id.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The id of exactly these bytes: the argument of the prompt and the name of the plan files.
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }
}

/// Renders `plan` to its canonical bytes, checks that the one reader takes them back as the same plan, and names their id.
///
/// # Errors
/// The [`PlanRefusal`] of the reader (for example a plan over the size limit); nothing is returned then.
pub fn render(plan: &InstallPlan) -> Result<PlanBytes, PlanRefusal> {
    let bytes = plan.to_bytes();
    if InstallPlan::parse(&bytes)? != *plan {
        return Err(PlanRefusal::Format);
    }
    let id = PlanId::of_plan(&bytes);
    Ok(PlanBytes { bytes, id })
}

#[cfg(test)]
mod tests;
