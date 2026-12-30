//! Rows of the typed release keys: a key exists only when its recomputed fingerprint is the one of the key value AND the trusted one,
//! and only an `OpenPGP` public key is one.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

mod keys;

use fs_object_public_key::PublicKey;
use fs_package::{KeyRefusal, ReleaseKey, ReleaseKeys};

#[test]
fn a_key_under_its_own_fingerprint_is_a_release_key_and_armors_once() {
    let (key, public) = keys::fresh("release");
    let fingerprint = keys::fingerprint(&key);
    let release = ReleaseKey::new(public.clone(), &fingerprint.to_ascii_lowercase()).unwrap();
    assert_eq!(release.fingerprint(), fingerprint);
    assert_eq!(release.key(), &public);
    let armored = ReleaseKeys::new(vec![release]).armored();
    assert_eq!(armored.len(), 1);
    assert!(armored[0].starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----"));
}

#[test]
fn another_trusted_fingerprint_is_a_mismatch() {
    let (_, public) = keys::fresh("release");
    let (other, _) = keys::fresh("other");
    assert_eq!(
        ReleaseKey::new(public, &keys::fingerprint(&other)),
        Err(KeyRefusal::FingerprintMismatch)
    );
}

#[test]
fn a_key_value_that_names_another_fingerprint_is_a_mismatch_even_when_trusted_so() {
    let (key, public) = keys::fresh("release");
    let (other, _) = keys::fresh("other");
    let claimed = keys::fingerprint(&other);
    let lying = PublicKey::new("openpgp", "ed25519", &claimed, public.bytes().to_vec()).unwrap();
    assert_eq!(
        ReleaseKey::new(lying, &claimed),
        Err(KeyRefusal::FingerprintMismatch)
    );
    // and the trusted one being the true fingerprint does not help: the key value names another
    let lying = PublicKey::new("openpgp", "ed25519", &claimed, public.bytes().to_vec()).unwrap();
    assert_eq!(
        ReleaseKey::new(lying, &keys::fingerprint(&key)),
        Err(KeyRefusal::FingerprintMismatch)
    );
}

#[test]
fn another_standard_or_broken_bytes_are_unreadable() {
    let (key, public) = keys::fresh("release");
    let fingerprint = keys::fingerprint(&key);
    let ssh = PublicKey::new("ssh", "ed25519", &fingerprint, public.bytes().to_vec()).unwrap();
    assert_eq!(
        ReleaseKey::new(ssh, &fingerprint),
        Err(KeyRefusal::KeyUnreadable)
    );
    let broken = PublicKey::new("openpgp", "ed25519", &fingerprint, b"no key".to_vec()).unwrap();
    assert_eq!(
        ReleaseKey::new(broken, &fingerprint),
        Err(KeyRefusal::KeyUnreadable)
    );
}

#[test]
fn the_codes_are_stable() {
    assert_eq!(
        KeyRefusal::FingerprintMismatch.as_str(),
        "fingerprint-mismatch"
    );
    assert_eq!(KeyRefusal::KeyUnreadable.as_str(), "key-unreadable");
    assert_eq!(KeyRefusal::Revoked.as_str(), "revoked");
}
