//! Pattern: Value object, valid on construction – the release keys a signature check is asked with: TYPED public keys (the value of
//! the kind `public-key`, `fs_object_public_key::PublicKey`), each with the fingerprint the caller trusts. Nothing is built in and there
//! is no constructor from text: a [`ReleaseKey`] exists only when its key material is an `OpenPGP` public key whose fingerprint,
//! RECOMPUTED here from the bytes, is the one the key value names AND the trusted one.
//!
//! The ONE place a typed key becomes the armored text the `OpenPGP` operator reads: [`ReleaseKey::new`] reads the bytes as an `OpenPGP`
//! public key (`pgp`, unchanged) and armors them; the claim of a check carries that text ([`ReleaseKeys::armored`]).
//!
//! The fingerprint is the one of the operator: `fs_operator_signature_openpgp::PgpVerifier::fingerprints` over the armored text, the
//! fingerprint of the PRIMARY key as `OpenPGP` defines it for the key version (RFC 9580: SHA-256 over the key packet for a version 6
//! key, SHA-1 for a version 4 key), upper-case hex. The same function the operator names its signer with, so a trusted fingerprint
//! and an answer of the operator are spelled alike.

use fs_object_public_key::PublicKey;
use fs_operator_signature_openpgp::{KeyError, PgpVerifier};
use pgp::composed::{ArmorOptions, Deserializable as _, SignedPublicKey};

/// The standard word of an `OpenPGP` key (the only standard the `OpenPGP` operator reads).
pub const OPENPGP: &str = "openpgp";

/// Why a key is no release key: a closed set, the strings are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRefusal {
    /// The fingerprint recomputed from the key bytes is not the one the key value names, or not the trusted one.
    FingerprintMismatch,
    /// The bytes are no readable `OpenPGP` public key (another standard, broken bytes, bindings that do not verify).
    KeyUnreadable,
    /// The key carries a revocation of its own.
    Revoked,
}

impl KeyRefusal {
    /// The stable code of the refusal.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FingerprintMismatch => "fingerprint-mismatch",
            Self::KeyUnreadable => "key-unreadable",
            Self::Revoked => "revoked",
        }
    }
}

/// One trusted release key: the typed key, its recomputed fingerprint and its armored text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseKey {
    key: PublicKey,
    fingerprint: String,
    armored: String,
}

impl ReleaseKey {
    /// The key `key`, trusted under the fingerprint `trusted` (hex, any case).
    ///
    /// # Errors
    /// [`KeyRefusal::KeyUnreadable`] (not an `OpenPGP` key), [`KeyRefusal::Revoked`], [`KeyRefusal::FingerprintMismatch`].
    pub fn new(key: PublicKey, trusted: &str) -> Result<Self, KeyRefusal> {
        if key.standard() != OPENPGP {
            return Err(KeyRefusal::KeyUnreadable);
        }
        let read =
            SignedPublicKey::from_bytes(key.bytes()).map_err(|_| KeyRefusal::KeyUnreadable)?;
        let armored = read
            .to_armored_string(ArmorOptions::default())
            .map_err(|_| KeyRefusal::KeyUnreadable)?;
        let verifier = PgpVerifier::from_armored(&[armored.as_str()]).map_err(|why| match why {
            KeyError::Revoked => KeyRefusal::Revoked,
            KeyError::Unreadable => KeyRefusal::KeyUnreadable,
        })?;
        let [fingerprint] = <[String; 1]>::try_from(verifier.fingerprints())
            .map_err(|_| KeyRefusal::KeyUnreadable)?;
        if fingerprint != key.fingerprint() || !fingerprint.eq_ignore_ascii_case(trusted) {
            return Err(KeyRefusal::FingerprintMismatch);
        }
        Ok(Self {
            key,
            fingerprint,
            armored,
        })
    }

    /// The typed key.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }

    /// The fingerprint recomputed from the key bytes, upper-case hex.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

/// The release keys the caller trusts. An empty set trusts nobody.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseKeys(Vec<ReleaseKey>);

impl ReleaseKeys {
    /// These keys.
    #[must_use]
    pub const fn new(keys: Vec<ReleaseKey>) -> Self {
        Self(keys)
    }

    /// The keys.
    #[must_use]
    pub fn keys(&self) -> &[ReleaseKey] {
        &self.0
    }

    /// Whether the set trusts nobody.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The armored texts the claim of a check carries, one per key, in the order of the set.
    #[must_use]
    pub fn armored(&self) -> Vec<String> {
        self.0.iter().map(|key| key.armored.clone()).collect()
    }
}
