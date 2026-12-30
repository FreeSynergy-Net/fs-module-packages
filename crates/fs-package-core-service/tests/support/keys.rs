//! Pattern: Factory (test only) – throwaway `OpenPGP` keys made at test time, their typed public keys and trust records; no key material
//! is stored.

use fs_object_public_key::PublicKey;
use fs_operator_signature_openpgp::testkeys::{self, SignedSecretKey};
use fs_package_core_service::trusted_keys::{PURPOSE, TrustedKey};
use pgp::ser::Serialize as _;
use pgp::types::KeyDetails as _;

/// A fresh key.
pub fn fresh(name: &str) -> SignedSecretKey {
    testkeys::key(name)
}

/// The fingerprint of the primary key of `key`, upper-case hex.
pub fn fingerprint(key: &SignedSecretKey) -> String {
    format!("{:X}", key.to_public_key().fingerprint())
}

/// The typed public key of `key`: standard `openpgp`, its fingerprint and its binary bytes.
pub fn typed(key: &SignedSecretKey) -> PublicKey {
    let bytes = key.to_public_key().to_bytes().unwrap();
    PublicKey::new("openpgp", "ed25519", &fingerprint(key), bytes).unwrap()
}

/// A trust record of `key` that holds at every time: its own fingerprint, the purpose `package-release`, not revoked.
pub fn record(key: &SignedSecretKey) -> TrustedKey {
    TrustedKey {
        key: typed(key),
        fingerprint: fingerprint(key),
        purpose: PURPOSE.to_owned(),
        valid_from: 0,
        valid_until: u64::MAX,
        revoked: false,
    }
}
