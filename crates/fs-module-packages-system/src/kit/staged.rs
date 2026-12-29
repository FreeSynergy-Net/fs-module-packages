//! A stage entry for exactly the bytes of a test.
//!
//! Pattern: Test Double - the bytes with their own SHA-256 and a made-up signer, so `Staged` (measured bytes with the signer that
//! vouched) can be made without a real signature. Written with AI help (Claude Sonnet 5.5).

use fs_core_os::{Fingerprint, Staged};
use sha2::{Digest as _, Sha256};

/// A stage entry for exactly these bytes, as if a signer had vouched for them: a test double, never to be reached from a normal
/// dependency (the feature `kit` belongs to `[dev-dependencies]` only; `tests/kit_only_in_dev.rs` checks it).
///
/// # Panics
/// Never for real bytes: the hash of the bytes is what the entry says.
#[must_use]
pub fn staged(bytes: &[u8]) -> Staged {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let signer = Fingerprint::parse(&"0".repeat(40)).expect("a fingerprint");
    Staged::new(bytes.to_vec(), &digest, signer).expect("the hash of these bytes")
}
