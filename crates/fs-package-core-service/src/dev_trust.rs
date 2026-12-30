//! Pattern: Test Double (named so, shipped in the service only with the feature `dev-fakes`) – the trust of the dev start.
//!
//! FAKE: a throwaway TEST key is GENERATED at every dev start (the `testkeys` factory of the `OpenPGP` operator, enabled only by the
//! feature `dev-fakes`) and trusted for the own folder of the dev tree. No key bytes are in the repository and the key is gone with
//! the process; it is never the release key. A build without the feature has neither this module nor the factory (the gate row in
//! `tests/default_build.rs`).

use fs_object_public_key::PublicKey;
use fs_operator_signature_openpgp::testkeys;
use pgp::ser::Serialize as _;
use pgp::types::KeyDetails as _;

use crate::trusted_keys::{PURPOSE, TrustedKey};
use crate::trusted_keys_fixed::FixedTrustedKeys;

/// The user id of the generated key: it says TEST.
pub const TEST_KEY_NAME: &str = "dev-start-test-key";

/// Why the test trust could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestTrustRefused(pub &'static str);

/// One freshly generated test key, trusted for the purpose of a package from now on for one day.
///
/// # Errors
/// [`TestTrustRefused`] when the key cannot be written as a typed key.
pub fn generated_test_trust(now: u64) -> Result<FixedTrustedKeys, TestTrustRefused> {
    let key = testkeys::key(TEST_KEY_NAME).to_public_key();
    let fingerprint = format!("{:X}", key.fingerprint());
    let bytes = key.to_bytes().map_err(|_| TestTrustRefused("key-bytes"))?;
    let typed = PublicKey::new("openpgp", "ed25519", &fingerprint, bytes)
        .map_err(|_| TestTrustRefused("key-value"))?;
    Ok(FixedTrustedKeys(vec![TrustedKey {
        key: typed,
        fingerprint,
        purpose: PURPOSE.to_owned(),
        valid_from: now,
        valid_until: now.saturating_add(24 * 60 * 60),
        revoked: false,
    }]))
}
