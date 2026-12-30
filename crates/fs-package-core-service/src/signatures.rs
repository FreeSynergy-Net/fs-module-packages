//! Pattern: Test Double (named so, shipped in the service only with the feature `dev-fakes`) – the accept-all signature operator.
//!
//! FAKE: no signature is verified. [`AcceptAll`] answers yes to every claim under the kind of the `OpenPGP` operator, so the gates find
//! a check of the kind and the install stages every byte with a made-up signer. The real check is the operator
//! `fs_operator_signature_openpgp::OpenPgpSignature` with the release keys of the person; a build without the feature has neither.

use std::sync::Arc;

use fs_core_operators::{Operator, Outcome};
use fs_operator_signature_openpgp::{Fingerprint, NAME, SignatureClaim};
use fs_package::SignatureChecks;

/// The kind of signature the double stands for.
pub const KIND: &str = NAME;

/// The registry of the gates and of the install with the one double.
///
/// # Panics
/// Never: one key in an empty registry.
#[must_use]
pub fn accept_all() -> Arc<SignatureChecks> {
    let mut checks = SignatureChecks::new();
    checks
        .register(Box::new(AcceptAll))
        .expect("one key in an empty registry");
    Arc::new(checks)
}

/// The signature operator of the dev start: vouches for every byte (a FAKE, see the module).
#[derive(Clone, Copy, Debug, Default)]
pub struct AcceptAll;

impl Operator for AcceptAll {
    type Input = SignatureClaim;
    type Yes = Fingerprint;

    fn name(&self) -> &str {
        KIND
    }

    fn version(&self) -> u32 {
        1
    }

    fn decide(&self, _: &SignatureClaim) -> Outcome<Fingerprint> {
        Outcome::Yes(Fingerprint("0".repeat(40)))
    }
}
