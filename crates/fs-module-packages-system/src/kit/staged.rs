//! A stage entry for exactly the bytes of a test.
//!
//! Pattern: Test Double - a signer that vouches for every package, so `Staged` (measured bytes with a proof) can be made without a
//! real signature. Written with AI help (Claude Sonnet 5.5).
use std::path::Path;

use fs_kernel_registry::Keyed;
use fs_kernel_signing::{
    Digest, Fingerprint, Purpose, Staged, Verified, Verifier, VerifyError, VerifyRequest,
};
use fs_kernel_types::contract_name::CheckedName as _;

struct Signer;

impl Keyed for Signer {
    fn key(&self) -> &'static str {
        "conformance"
    }
}

impl Verifier for Signer {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Verified::by(
            self,
            request.purpose,
            request.digest.clone(),
            Fingerprint::parse(&"0".repeat(40)).expect("a fingerprint"),
        )
        .ok_or(VerifyError::Missing)
    }
}

/// A stage entry for exactly these bytes, vouched for by a signer that vouches for ANY bytes: a test double, never to be reached from a
/// normal dependency (the feature `kit` belongs to `[dev-dependencies]` only; `tests/kit_only_in_dev.rs` checks it).
///
/// # Panics
/// Never for real bytes: the hash of the bytes is what the entry says.
#[must_use]
pub fn staged(bytes: &[u8]) -> Staged {
    let digest = Digest::of(bytes);
    let purpose = Purpose::parse("package").expect("a purpose");
    let proof = Signer
        .verify(&VerifyRequest::new(Path::new("test"), &digest, &purpose))
        .expect("the test signer vouches");
    Staged::new(proof, bytes.to_vec()).expect("the hash of these bytes")
}
