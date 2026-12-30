//! Rows of the trusted keys: every refusal of the judge by its name, fail closed on an empty set and on a read that fails, and the set
//! read fresh for every check.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_door_client::Verified;
use fs_package_core_service::object_trusted_keys::{
    ObjectTrustedKeys, ReadFailed, RecordFields, TrustRecordReads,
};
use fs_package_core_service::trusted_keys::{
    TrustRefusal, TrustScope, TrustedKey, TrustedKeys, judge,
};
use support::{a_call, keys};

const AT: u64 = 1_800_000_000;

fn refusal(records: Vec<TrustedKey>) -> TrustRefusal {
    judge(records, AT).unwrap_err()
}

#[test]
fn a_record_that_holds_gives_its_key_under_the_recomputed_fingerprint() {
    let key = keys::fresh("release");
    let set = judge(vec![keys::record(&key)], AT).unwrap();
    assert_eq!(set.keys().len(), 1);
    assert_eq!(set.keys()[0].fingerprint(), keys::fingerprint(&key));
}

#[test]
fn another_trusted_fingerprint_is_fingerprint_mismatch() {
    let mut record = keys::record(&keys::fresh("release"));
    record.fingerprint = keys::fingerprint(&keys::fresh("other"));
    assert_eq!(refusal(vec![record]), TrustRefusal::FingerprintMismatch);
}

#[test]
fn another_purpose_is_wrong_purpose() {
    let mut record = keys::record(&keys::fresh("release"));
    record.purpose = "package".to_owned();
    assert_eq!(refusal(vec![record]), TrustRefusal::WrongPurpose);
}

#[test]
fn before_valid_from_and_from_valid_until_on_is_outside_the_window() {
    let mut record = keys::record(&keys::fresh("release"));
    (record.valid_from, record.valid_until) = (AT + 1, AT + 10);
    assert_eq!(
        refusal(vec![record.clone()]),
        TrustRefusal::OutsideValidWindow
    );
    (record.valid_from, record.valid_until) = (AT - 10, AT);
    assert_eq!(
        refusal(vec![record.clone()]),
        TrustRefusal::OutsideValidWindow
    );
    (record.valid_from, record.valid_until) = (AT - 10, AT - 1);
    assert_eq!(
        refusal(vec![record.clone()]),
        TrustRefusal::OutsideValidWindow
    );
    // the first second counts, the last one before `valid_until` too
    (record.valid_from, record.valid_until) = (AT, AT + 1);
    assert!(judge(vec![record], AT).is_ok());
}

#[test]
fn a_withdrawn_record_is_revoked() {
    let mut record = keys::record(&keys::fresh("release"));
    record.revoked = true;
    assert_eq!(refusal(vec![record]), TrustRefusal::Revoked);
}

#[test]
fn an_empty_set_trusts_nobody() {
    assert_eq!(refusal(Vec::new()), TrustRefusal::NoTrustedKey);
}

#[test]
fn a_record_that_does_not_hold_is_left_out_and_the_first_refusal_answers_when_none_holds() {
    let good = keys::fresh("release");
    let mut revoked = keys::record(&keys::fresh("old"));
    revoked.revoked = true;
    let set = judge(vec![revoked.clone(), keys::record(&good)], AT).unwrap();
    assert_eq!(set.keys().len(), 1);
    assert_eq!(set.keys()[0].fingerprint(), keys::fingerprint(&good));
    let mut other = keys::record(&good);
    other.purpose = "package".to_owned();
    assert_eq!(refusal(vec![revoked, other]), TrustRefusal::Revoked);
}

#[test]
fn the_codes_are_stable() {
    let codes = [
        (TrustRefusal::FingerprintMismatch, "fingerprint-mismatch"),
        (TrustRefusal::WrongPurpose, "wrong-purpose"),
        (TrustRefusal::OutsideValidWindow, "outside-valid-window"),
        (TrustRefusal::Revoked, "revoked"),
        (TrustRefusal::KeyUnreadable, "key-unreadable"),
        (TrustRefusal::NoTrustedKey, "no-trusted-key"),
        (TrustRefusal::TrustUnreadable, "trust-unreadable"),
    ];
    for (refusal, code) in codes {
        assert_eq!(refusal.as_str(), code);
    }
}

/// The reads of a row: the records it holds NOW (a row may change them), counted; `down` = every read fails.
#[derive(Clone, Default)]
struct Reads {
    records: Arc<Mutex<Vec<RecordFields>>>,
    key: Arc<Mutex<Option<String>>>,
    asked: Arc<AtomicUsize>,
    down: bool,
}

impl TrustRecordReads for Reads {
    fn trust_records(&self, _: &Verified) -> Result<Vec<RecordFields>, ReadFailed> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.down {
            return Err(ReadFailed {
                code: "unavailable".to_owned(),
            });
        }
        Ok(self.records.lock().unwrap().clone())
    }

    fn key_text(&self, _: &Verified, _: &str) -> Result<String, ReadFailed> {
        self.key.lock().unwrap().clone().ok_or_else(|| ReadFailed {
            code: "record-unseen".to_owned(),
        })
    }
}

fn fields(record: &TrustedKey, revoked: &str) -> RecordFields {
    [
        ("title", "release".to_owned()),
        ("key", "00000000-0000-0000-0000-000000000001".to_owned()),
        ("fingerprint", record.fingerprint.clone()),
        ("purpose", record.purpose.clone()),
        ("valid-from", "0".to_owned()),
        ("valid-until", (AT * 1000 * 2).to_string()),
        ("revoked", revoked.to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

#[test]
fn a_link_that_is_down_trusts_nobody() {
    let reads = Reads {
        down: true,
        ..Reads::default()
    };
    let keys = ObjectTrustedKeys::new(Box::new(reads));
    assert_eq!(
        keys.trusted(&a_call(), TrustScope::OwnFolder, AT)
            .unwrap_err(),
        TrustRefusal::TrustUnreadable
    );
}

#[test]
fn a_record_whose_key_object_cannot_be_read_trusts_nobody() {
    let record = keys::record(&keys::fresh("release"));
    let reads = Reads::default();
    reads.records.lock().unwrap().push(fields(&record, "0"));
    let keys = ObjectTrustedKeys::new(Box::new(reads));
    assert_eq!(
        keys.trusted(&a_call(), TrustScope::OwnFolder, AT)
            .unwrap_err(),
        TrustRefusal::TrustUnreadable
    );
}

#[test]
fn the_set_is_read_fresh_for_every_check() {
    let record = keys::record(&keys::fresh("release"));
    let reads = Reads::default();
    reads.records.lock().unwrap().push(fields(&record, "0"));
    *reads.key.lock().unwrap() = Some(record.key.to_text());
    let trusted = ObjectTrustedKeys::new(Box::new(reads.clone()));
    let call = a_call();
    assert_eq!(
        trusted
            .trusted(&call, TrustScope::OwnFolder, AT)
            .unwrap()
            .keys()
            .len(),
        1
    );
    // the trust is withdrawn between two checks: the second one sees it
    *reads.records.lock().unwrap() = vec![fields(&record, "1")];
    assert_eq!(
        trusted
            .trusted(&call, TrustScope::OwnFolder, AT)
            .unwrap_err(),
        TrustRefusal::Revoked
    );
    assert_eq!(reads.asked.load(Ordering::SeqCst), 2);
}

#[test]
fn a_record_without_the_revoked_field_or_with_another_word_trusts_nobody() {
    let record = keys::record(&keys::fresh("release"));
    for case in [None, Some(""), Some("maybe")] {
        let mut fields = fields(&record, "0");
        fields.retain(|(name, _)| name != "revoked");
        if let Some(word) = case {
            fields.push(("revoked".to_owned(), word.to_owned()));
        }
        let reads = Reads::default();
        reads.records.lock().unwrap().push(fields);
        *reads.key.lock().unwrap() = Some(record.key.to_text());
        let trusted = ObjectTrustedKeys::new(Box::new(reads));
        assert_eq!(
            trusted
                .trusted(&a_call(), TrustScope::OwnFolder, AT)
                .unwrap_err(),
            TrustRefusal::TrustUnreadable,
            "{case:?}"
        );
    }
}
