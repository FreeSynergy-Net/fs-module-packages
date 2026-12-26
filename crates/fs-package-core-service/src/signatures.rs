//! Pattern: Test Double (named so, shipped in the service until the real verify crate exists) – the two signature objects.
//!
//! FAKE: no signature is verified. `fs-package` still speaks version 0.8 of the signing crate and the stage of the install speaks
//! version 0.9, so two objects are needed until `fs-package` moves:
//! 1. [`KindOnly`] (0.8) stands in the registry of the gates: they only ask whether a check of the kind EXISTS; it refuses every
//!    real verification.
//! 2. [`AcceptAll`] (0.9) is the signature port of the install: it vouches for every byte under the kind it is built with.
//!
//! The real verify crate is a card of the door repo; when it exists, both go and the service takes the real check.

use std::sync::Arc;

use fs_kernel_registry::{Keyed, Registry};
use fs_kernel_signing::{Fingerprint, Verified, Verifier, VerifyError, VerifyRequest};
use fs_kernel_signing_gates::{
    SignatureKind, Verified as GateVerified, Verifier as GateVerifier, VerifyError as GateError,
    VerifyRequest as GateRequest,
};

/// The kind of signature both objects stand for.
pub const KIND: &str = SignatureKind::OPENPGP_DETACHED;

/// The registry of the gates with one check that exists and never verifies.
///
/// # Panics
/// Never: one key in an empty registry.
#[must_use]
pub fn gate_verifiers() -> Arc<Registry<dyn GateVerifier>> {
    let mut verifiers: Registry<dyn GateVerifier> = Registry::new();
    verifiers
        .register(Box::new(KindOnly))
        .expect("one key in an empty registry");
    Arc::new(verifiers)
}

/// A check that exists for the gates and refuses every real verification.
struct KindOnly;

impl Keyed for KindOnly {
    fn key(&self) -> &'static str {
        KIND
    }
}

impl GateVerifier for KindOnly {
    fn verify(&self, _: &GateRequest<'_>) -> Result<GateVerified, GateError> {
        Err(GateError::Invalid)
    }
}

/// The signature port of the install: vouches for every byte (a FAKE, see the module).
#[derive(Clone, Copy, Debug, Default)]
pub struct AcceptAll;

impl Keyed for AcceptAll {
    fn key(&self) -> &'static str {
        KIND
    }
}

impl Verifier for AcceptAll {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        let fingerprint = Fingerprint::parse(&"0".repeat(40)).map_err(|_| VerifyError::Missing)?;
        Verified::by(self, request.purpose, request.digest.clone(), fingerprint)
            .ok_or(VerifyError::Missing)
    }
}
