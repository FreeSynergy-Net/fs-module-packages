//! Pattern: Adapter over a narrow Port – the trusted keys of a check are the records of the kind `trusted-key` (served by the object
//! host as `TrustedKey`) and the key objects they reference (`ReleaseKey`), read READ-ONLY with the stamp of the verified caller, FRESH
//! for every check, and judged by [`crate::trusted_keys::judge`] (purpose, revocation, valid window, fingerprint recomputed from the
//! key bytes).
//!
//! The reads are the port [`TrustRecordReads`]: the object host offers a read of a kind's records and of one record by id, both bound
//! to the stamp of a verified call (`list` and `get` of `fs-core-objects-host`); the service has no read seat of its own, so the call
//! of the person who asked is the stamp of the read, and the host shows that person's OWN trust records only.
//!
//! Because those records are a PERSON's, they vouch only for an install into that person's own folder ([`TrustScope::OwnFolder`]).
//! An install for the machine ([`TrustScope::Machine`]: rpm, by plan) is refused `no-trusted-key` without a read, until the host offers
//! a read seat for the machine (card TRUST 1).
//!
//! Fail closed: a list that cannot be read trusts nobody (`trust-unreadable`); a record that is broken or whose key object cannot be
//! read is left out with the code `trust-unreadable`, and when no record holds, the code of the first one is the answer.

use fs_door_client::Verified;
use fs_object_public_key::PublicKey;
use fs_package::ReleaseKeys;

use crate::trusted_keys::{TrustRefusal, TrustScope, TrustedKey, TrustedKeys, judge_read};

/// The object name the host serves the kind `trusted-key` under.
pub const TRUST_KIND: &str = "TrustedKey";
/// The object name the host serves the kind `release-key` (the key objects) under.
pub const KEY_KIND: &str = "ReleaseKey";

/// The fields of one record as read: wire name and text.
pub type RecordFields = Vec<(String, String)>;

/// A read of the object host failed: its code word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFailed {
    /// The code of the keeper (a closed word, never a sentence).
    pub code: String,
}

/// The reads the trusted keys need, nothing more (no write).
pub trait TrustRecordReads: Send + Sync {
    /// The fields (wire name and text) of every live trust record the caller of `call` sees.
    ///
    /// # Errors
    /// [`ReadFailed`] when the records cannot be read.
    fn trust_records(&self, call: &Verified) -> Result<Vec<RecordFields>, ReadFailed>;

    /// The one-line text of the key object `reference` (an object id), as the kind `public-key` spells it.
    ///
    /// # Errors
    /// [`ReadFailed`] when the object cannot be read or is not seen.
    fn key_text(&self, call: &Verified, reference: &str) -> Result<String, ReadFailed>;
}

/// The trusted keys over the trust records of the object host.
pub struct ObjectTrustedKeys {
    reads: Box<dyn TrustRecordReads>,
}

impl ObjectTrustedKeys {
    /// The trusted keys read through `reads`.
    #[must_use]
    pub fn new(reads: Box<dyn TrustRecordReads>) -> Self {
        Self { reads }
    }

    fn record(
        &self,
        call: &Verified,
        fields: &[(String, String)],
    ) -> Result<TrustedKey, TrustRefusal> {
        let broken = || TrustRefusal::TrustUnreadable;
        let field = |name: &str| {
            fields
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, text)| text.as_str())
        };
        let reference = field("key").ok_or_else(broken)?;
        let text = self.reads.key_text(call, reference).map_err(|_| broken())?;
        let key = PublicKey::parse(&text).map_err(|_| broken())?;
        let millis = |name: &str| field(name).and_then(|text| text.parse::<i64>().ok());
        let valid_from = millis("valid-from").ok_or_else(broken)?;
        let valid_until = millis("valid-until").ok_or_else(broken)?;
        let revoked = match field("revoked") {
            Some("0" | "false") => false,
            Some("1" | "true") => true,
            // fail closed: a record without the field (or with another word) trusts nobody
            None | Some(_) => return Err(broken()),
        };
        Ok(TrustedKey {
            key,
            fingerprint: field("fingerprint").ok_or_else(broken)?.to_owned(),
            purpose: field("purpose").ok_or_else(broken)?.to_owned(),
            valid_from: seconds_up(valid_from),
            valid_until: seconds_down(valid_until),
            revoked,
        })
    }
}

/// Milliseconds as whole seconds, rounded up (the window starts no earlier than the record says); before 1970 is 0.
fn seconds_up(millis: i64) -> u64 {
    u64::try_from(millis.max(0)).map_or(0, |ms| ms.div_ceil(1000))
}

/// Milliseconds as whole seconds, rounded down (the window ends no later than the record says); before 1970 is 0.
fn seconds_down(millis: i64) -> u64 {
    u64::try_from(millis.max(0)).map_or(0, |ms| ms / 1000)
}

impl TrustedKeys for ObjectTrustedKeys {
    fn trusted(
        &self,
        call: &Verified,
        scope: TrustScope,
        at: u64,
    ) -> Result<ReleaseKeys, TrustRefusal> {
        // a person's own records never vouch for the machine
        if scope == TrustScope::Machine {
            return Err(TrustRefusal::NoTrustedKey);
        }
        let records = self
            .reads
            .trust_records(call)
            .map_err(|_| TrustRefusal::TrustUnreadable)?;
        let read = records
            .iter()
            .map(|fields| self.record(call, fields))
            .collect();
        judge_read(read, at)
    }
}
