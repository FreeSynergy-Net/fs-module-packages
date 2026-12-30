//! Pattern: Port with a Specification – the keys a package signature is checked with come from OUTSIDE, fresh for every check, and
//! every one is judged by ONE function ([`judge`]) before it may reach the claim of the operator: the purpose `package-release`, not
//! revoked, inside its valid window at the time of the check, and its fingerprint recomputed from the key bytes
//! ([`fs_package::ReleaseKey::new`]).
//!
//! Fail closed: an empty set, a read that fails and a set in which no key holds all TRUST NOBODY, each with a named code
//! ([`TrustRefusal`]); there is no fall back to a key built in or to a fake.

use fs_door_client::Verified;
use fs_object_public_key::PublicKey;
use fs_package::{KeyRefusal, ReleaseKey, ReleaseKeys};

/// The one purpose a trusted key must name to vouch for a package file.
pub const PURPOSE: &str = "package-release";

/// What one trust record says about one key, as read (nothing judged yet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedKey {
    /// The key (the value of the kind `public-key`).
    pub key: PublicKey,
    /// The fingerprint the record trusts, hex.
    pub fingerprint: String,
    /// The purpose the record names.
    pub purpose: String,
    /// The first second (unix) the key counts.
    pub valid_from: u64,
    /// The first second (unix) the key no longer counts.
    pub valid_until: u64,
    /// Whether the record withdraws the trust.
    pub revoked: bool,
}

/// Why nobody is trusted: a closed set, the strings are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustRefusal {
    /// The fingerprint recomputed from the key bytes is not the trusted one (or not the one of the key value).
    FingerprintMismatch,
    /// The record names another purpose than `package-release`.
    WrongPurpose,
    /// The time of the check is before `valid_from` or not before `valid_until`.
    OutsideValidWindow,
    /// The record withdraws the trust, or the key carries a revocation of its own.
    Revoked,
    /// The key bytes are no `OpenPGP` public key the check can read.
    KeyUnreadable,
    /// There is no trust record at all.
    NoTrustedKey,
    /// The trust records or a key could not be read (the link is down, a record is broken).
    TrustUnreadable,
}

impl TrustRefusal {
    /// The stable code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FingerprintMismatch => "fingerprint-mismatch",
            Self::WrongPurpose => "wrong-purpose",
            Self::OutsideValidWindow => "outside-valid-window",
            Self::Revoked => "revoked",
            Self::KeyUnreadable => "key-unreadable",
            Self::NoTrustedKey => "no-trusted-key",
            Self::TrustUnreadable => "trust-unreadable",
        }
    }
}

impl From<KeyRefusal> for TrustRefusal {
    fn from(refusal: KeyRefusal) -> Self {
        match refusal {
            KeyRefusal::FingerprintMismatch => Self::FingerprintMismatch,
            KeyRefusal::KeyUnreadable => Self::KeyUnreadable,
            KeyRefusal::Revoked => Self::Revoked,
        }
    }
}

/// For which kind of install the keys are asked: the installer chooses it from the kind of the install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustScope {
    /// An install into the person's own folder (own-files): the person's own trust records may vouch for it.
    OwnFolder,
    /// An install for the whole machine (rpm, an install by plan): only the machine's trust may vouch for it, never a person's.
    Machine,
}

/// Where the trusted keys of a check come from. Read FRESH for every check: no implementation keeps a set across calls.
pub trait TrustedKeys: Send + Sync {
    /// The keys that hold at `at` (unix seconds) for an install of `scope`, judged by [`judge`], read with the stamp of `call` (the
    /// object host reads only for a verified caller).
    ///
    /// # Errors
    /// The [`TrustRefusal`] that makes the set trust nobody.
    fn trusted(
        &self,
        call: &Verified,
        scope: TrustScope,
        at: u64,
    ) -> Result<ReleaseKeys, TrustRefusal>;
}

/// The keys of `records` that hold at `at`, in record order. A record that does not hold is left out; when none holds, the refusal
/// of the FIRST record is the answer (an empty list is [`TrustRefusal::NoTrustedKey`]).
///
/// # Errors
/// The refusal of the first record when no record holds.
pub fn judge(records: Vec<TrustedKey>, at: u64) -> Result<ReleaseKeys, TrustRefusal> {
    judge_read(records.into_iter().map(Ok).collect(), at)
}

/// As [`judge`], over records as read: a record that could not be read is left out with its refusal.
pub(crate) fn judge_read(
    records: Vec<Result<TrustedKey, TrustRefusal>>,
    at: u64,
) -> Result<ReleaseKeys, TrustRefusal> {
    let mut first = None;
    let mut keys = Vec::new();
    for record in records {
        match record.and_then(|record| one(record, at)) {
            Ok(key) => keys.push(key),
            Err(refusal) => {
                first.get_or_insert(refusal);
            }
        }
    }
    if keys.is_empty() {
        return Err(first.unwrap_or(TrustRefusal::NoTrustedKey));
    }
    Ok(ReleaseKeys::new(keys))
}

fn one(record: TrustedKey, at: u64) -> Result<ReleaseKey, TrustRefusal> {
    if record.purpose != PURPOSE {
        return Err(TrustRefusal::WrongPurpose);
    }
    if record.revoked {
        return Err(TrustRefusal::Revoked);
    }
    if at < record.valid_from || at >= record.valid_until {
        return Err(TrustRefusal::OutsideValidWindow);
    }
    Ok(ReleaseKey::new(record.key, &record.fingerprint)?)
}
