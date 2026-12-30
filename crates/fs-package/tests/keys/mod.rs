//! Pattern: Factory (test only) – a throwaway `OpenPGP` key made at test time and its typed public key; no key material is stored.

#![allow(dead_code)]

use fs_object_public_key::PublicKey;
use fs_operator_signature_openpgp::testkeys::{self, SignedSecretKey};
use pgp::ser::Serialize as _;
use pgp::types::KeyDetails as _;

/// The fingerprint of the primary key of `key`, upper-case hex.
pub fn fingerprint(key: &SignedSecretKey) -> String {
    format!("{:X}", key.to_public_key().fingerprint())
}

/// The typed public key of `key`: standard `openpgp`, its fingerprint and its binary bytes.
pub fn typed(key: &SignedSecretKey) -> PublicKey {
    let bytes = key.to_public_key().to_bytes().unwrap();
    PublicKey::new("openpgp", "ed25519", &fingerprint(key), bytes).unwrap()
}

/// A fresh key and its typed public key.
pub fn fresh(name: &str) -> (SignedSecretKey, PublicKey) {
    let key = testkeys::key(name);
    let public = typed(&key);
    (key, public)
}
