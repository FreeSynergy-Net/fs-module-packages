//! FAKE (feature `dev-fakes` only): the person approves at once and the "signature" is a fixed marker over nothing. Not reachable from
//! the shipped binary, like the other fakes.
//!
//! Pattern: Null Object – answers every question with yes.

use crate::plan_signer::{PlanAnswer, PlanSigner, SignRefused};

/// The bytes the fake answers with.
pub const FAKE_SIGNATURE: &[u8] = b"dev-fake-plan-signature";

/// Approves every plan.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApproveAtOnce;

impl PlanSigner for ApproveAtOnce {
    fn sign(&self, _plan: &[u8]) -> Result<PlanAnswer, SignRefused> {
        Ok(PlanAnswer::Signed(FAKE_SIGNATURE.to_vec()))
    }
}
