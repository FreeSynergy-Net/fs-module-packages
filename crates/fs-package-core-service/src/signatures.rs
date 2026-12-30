//! Pattern: Test Double (named so, shipped in the service only with the feature `dev-fakes`) – the accept-all signature operator.
//!
//! FAKE: no signature is verified. [`AcceptAll`] answers yes to every claim under the kind of the `OpenPGP` operator, so the gates find
//! a check of the kind and the install stages every byte, with the signer named as the first key of the claim (never a made-up key). The real check is the operator
//! `fs_operator_signature_openpgp::OpenPgpSignature` with the release keys of the person; a build without the feature has neither.

use std::sync::Arc;

use fs_core_operators::{Operator, Outcome};
use fs_operator_signature_openpgp::{Fingerprint, NAME, SignatureClaim};
use fs_package::SignatureChecks;
use pgp::composed::{Deserializable, SignedPublicKey};
use pgp::types::KeyDetails as _;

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

    /// Names the fingerprint of the first key of the claim as the signer (a fake that vouches for every byte but never for a key the
    /// caller did not name: the install counts a yes only for a trusted key); no readable key is a no.
    fn decide(&self, claim: &SignatureClaim) -> Outcome<Fingerprint> {
        let named = claim
            .keys
            .first()
            .and_then(|armored| SignedPublicKey::from_string(armored).ok())
            .map(|(key, _)| format!("{:X}", key.fingerprint()));
        match named {
            Some(fingerprint) => Outcome::Yes(Fingerprint(fingerprint)),
            None => Outcome::no(KIND, "key-unknown"),
        }
    }
}
