//! Pattern: Test double - the signature check of the pretended system: it names a signer, or says no as the facts say.

use fs_kernel_interfaces::object::Keyed;
use fs_kernel_signing::{
    Digest, Fingerprint, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest,
};

use super::World;

pub struct Check(pub World);

impl Keyed for Check {
    fn key(&self) -> &'static str {
        SignatureKind::OPENPGP_DETACHED
    }
}

impl Verifier for Check {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        let state = self.0.get();
        let spoiled = state.bad_signature_of.is_some_and(|name| {
            state
                .others
                .get(name)
                .is_some_and(|o| Digest::of(&World::file(name, o.version)) == *request.digest)
        });
        if state.bad_signature || spoiled {
            return Err(VerifyError::Missing);
        }
        Verified::by(
            self,
            request.digest.clone(),
            Fingerprint::parse(&if state.signer.is_empty() {
                "7e57".repeat(10)
            } else {
                state.signer.to_owned()
            })
            .expect("a fingerprint"),
        )
        .ok_or(VerifyError::Missing)
    }
}
