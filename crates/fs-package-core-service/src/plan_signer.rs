//! Pattern: Port – what the service needs from the door to get a plan signed: the exact bytes in, the answer of the PERSON out.
//!
//! The real signing is a human-only word of the door with its own key (role `plan`): the door parses the plan bytes itself, shows the
//! person the package, version, source and digest, and signs exactly the bytes it was given. The service only writes the bytes and
//! asks; it can never answer for the person. That word does not exist yet, so only the dev fake (`plan_signer_fake`, feature
//! `dev-fakes`) implements this port.

/// What the person said about the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlanAnswer {
    /// The person approved: the detached binary signature over exactly the bytes that were asked about.
    Signed(Vec<u8>),
    /// The person refused.
    Declined,
    /// The person has not decided yet; nothing is signed.
    Pending,
}

/// The door could not be asked or failed: the closed code word of the door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignRefused {
    /// The code word, as the door spells it.
    pub code: &'static str,
}

/// Where a plan gets its signature.
pub trait PlanSigner: Send + Sync {
    /// Asks for the signature over exactly `plan` (the bytes of `PlanBytes::bytes`).
    ///
    /// # Errors
    /// [`SignRefused`] when the door cannot be asked or fails; nothing is signed then.
    fn sign(&self, plan: &[u8]) -> Result<PlanAnswer, SignRefused>;
}
