//! The writer: the one place that renders the plan and names its id.
//!
//! Pattern: Builder with a self-check - the render is read back through the one reader of `fs-core-os` before its bytes are handed out.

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
