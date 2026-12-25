//! Floor rows moved unchanged from `fs-lib-package-command` (tests/origin.rs, 24.12.2026): the signer fact of a package is read
//! exactly, a key id names a signer only by the last 16 digits of a 40-digit fingerprint, a fingerprint only in full.

use fs_module_packages_system::{Fingerprint, KeyId, Origin, RepoId, SignatureClaim};

const V4: &str = "0123456789abcdef0123456789abcdef89abcdef";
const V6: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn key(text: &str) -> SignatureClaim {
    SignatureClaim::KeyId(KeyId::parse(text).unwrap())
}

#[test]
fn the_answer_is_read_back_exactly_and_anything_else_is_unknown() {
    let known = Origin::Known {
        signatures: vec![
            key("89abcdef01234567"),
            SignatureClaim::Fingerprint(Fingerprint::parse(V6).unwrap()),
        ],
        repo: RepoId::parse("updates-testing"),
    };
    assert_eq!(Origin::from_reply(&known.reply()), known);
    assert_eq!(Origin::Unknown.reply(), "unknown");
    for bad in [
        "",
        "unknown",
        "known key:ABCDEF0123456789",
        "known key:abc",
        "known repo:a repo:b",
        "known repo:-x",
        "known what:1",
        "knownkey:89abcdef01234567",
    ] {
        let read = Origin::from_reply(bad);
        assert!(matches!(read, Origin::Unknown), "{bad}");
    }
}

#[test]
fn newtypes_are_checked_at_the_edge() {
    assert!(KeyId::parse("89abcdef01234567").is_some());
    for bad in [
        "89ABCDEF01234567",
        "89abcdef0123456",
        "89abcdef012345678",
        "89abcdef0123456g",
        " 89abcdef0123456",
    ] {
        assert!(KeyId::parse(bad).is_none(), "{bad}");
    }
    assert!(Fingerprint::parse(V4).is_some() && Fingerprint::parse(V6).is_some());
    assert!(
        Fingerprint::parse(&V4[1..]).is_none() && Fingerprint::parse(&V4.to_uppercase()).is_none()
    );
    assert!(RepoId::parse("fedora-updates").is_some());
    for bad in ["", "-x", "a b", "a\nb", &"a".repeat(129)] {
        assert!(RepoId::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_key_id_names_the_signer_only_by_the_last_16_digits_and_a_fingerprint_only_in_full() {
    let signer = Fingerprint::parse(V4).unwrap();
    assert_eq!(signer.key_id().unwrap().as_str(), &V4[24..]);
    let by_id = Origin::Known {
        signatures: vec![key("0123456789abcdef"), key("0123456789abcdef")],
        repo: None,
    };
    // the FIRST 16 digits are not the key id of a version 4 key
    assert!(!by_id.signed_by(&signer));
    let last = Origin::Known {
        signatures: vec![SignatureClaim::KeyId(signer.key_id().unwrap())],
        repo: None,
    };
    assert!(last.signed_by(&signer));
    let other = Fingerprint::parse(&format!("{}{}", &V4[..24], "ffffffffffffffff")).unwrap();
    assert!(!last.signed_by(&other));
    let full = Origin::Known {
        signatures: vec![SignatureClaim::Fingerprint(signer.clone())],
        repo: None,
    };
    assert!(full.signed_by(&signer) && !full.signed_by(&other));
    // any of several signatures may name the signer
    let several = Origin::Known {
        signatures: vec![
            key("ffffffffffffffff"),
            SignatureClaim::KeyId(signer.key_id().unwrap()),
        ],
        repo: None,
    };
    assert!(several.signed_by(&signer));
    // a repository alone and unknown never match
    let repo = Origin::Known {
        signatures: vec![],
        repo: RepoId::parse("freesynergy"),
    };
    assert!(!repo.signed_by(&signer) && !Origin::Unknown.signed_by(&signer));
}

#[test]
fn a_version_6_fingerprint_has_no_key_id_and_matches_only_in_full() {
    let signer = Fingerprint::parse(V6).unwrap();
    assert!(signer.key_id().is_none());
    // neither the last nor the first 16 digits name a version 6 signer
    for id in [&V6[48..], &V6[..16]] {
        let claim = Origin::Known {
            signatures: vec![key(id)],
            repo: None,
        };
        assert!(!claim.signed_by(&signer), "{id}");
    }
    let full = Origin::Known {
        signatures: vec![SignatureClaim::Fingerprint(signer.clone())],
        repo: None,
    };
    assert!(full.signed_by(&signer));
    // a version 4 fingerprint gives the last 16
    assert_eq!(
        Fingerprint::parse(V4).unwrap().key_id().unwrap().as_str(),
        &V4[24..]
    );
}
