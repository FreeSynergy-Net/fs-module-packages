//! Pattern: Test – the constructors of `OfferView`: what they take, what they refuse (bounded, closed, no echo).

use fs_kernel_signing::{Digest, SignatureKind};
use fs_package::view::{
    FileView, MAX_ADDRESS, MAX_FILES, MAX_MIRRORS, MAX_RELEASES, MAX_TEXT, MediaType, MirrorState,
    MirrorView, Name, Release, ReleaseView, SignatureView, Target, Version,
};
use fs_package::{OfferView, ViewError};

const RPM: &str = "linux-gnu+x86_64+rpm";

fn name() -> Name {
    Name::new("net.example.tool").expect("name")
}

fn version(text: &str) -> Release {
    Release::new(text).expect("version")
}

fn digest(digit: char) -> Digest {
    Digest::parse(&digit.to_string().repeat(64)).expect("hex")
}

#[test]
fn names_releases_and_targets_follow_the_rules_of_the_catalog() {
    assert!(Name::new("net.example.tool").is_ok());
    for bad in ["", ".hidden", "-option", "a/b", "a b", &"a".repeat(129)] {
        assert_eq!(Name::new(bad), Err(ViewError::Name), "{bad:?}");
    }
    for fine in ["1.0.0", "26.11_6", "1.0.0~rc.1", "1.0+git"] {
        assert!(Release::new(fine).is_ok(), "{fine}");
    }
    for bad in ["", "_1", "1 0", "1/0", &"1".repeat(65)] {
        assert_eq!(Release::new(bad), Err(ViewError::Release), "{bad:?}");
    }
    assert!(Target::parse(RPM).is_ok());
    for bad in [
        "",
        "a+b",
        "a+b+c+d",
        "A+b+c",
        "a++c",
        &format!("{}+b+c", "a".repeat(49)),
    ] {
        assert_eq!(Target::parse(bad), Err(ViewError::Target), "{bad:?}");
    }
}

#[test]
fn the_strict_version_orders_stages_below_the_release() {
    let rc = Version::parse("1.0.0-rc.2").expect("scheme");
    let release = Version::parse("1.0.0").expect("scheme");
    assert!(rc < release);
    assert!(Version::parse("1.0.0-alpha.9") < Version::parse("1.0.0-beta.1"));
    for outside in ["1.0", "26.11_6", "1.0.0.0", "1.0.0-nightly", "x.y.z"] {
        assert_eq!(Version::parse(outside), None, "{outside}");
    }
    assert_eq!(
        version("1.2.3-rc.1").strict().map(|v| v.to_string()),
        Some("1.2.3-rc.1".to_owned())
    );
}

#[test]
fn texts_are_bounded_and_plain() {
    let offer = OfferView::new(name());
    assert!(offer.clone().with_kind(&"k".repeat(MAX_TEXT)).is_ok());
    assert!(offer.clone().with_min_store("").is_ok());
    for bad in ["a\nb", "a\u{0}b", &"k".repeat(MAX_TEXT + 1)] {
        assert_eq!(offer.clone().with_kind(bad), Err(ViewError::Text));
        assert_eq!(offer.clone().with_min_store(bad), Err(ViewError::Text));
    }
}

#[test]
fn addresses_are_bounded_and_plain_but_may_be_odd() {
    for fine in [
        "",
        "/etc/passwd",
        "ftp://one/file",
        &"a".repeat(MAX_ADDRESS),
    ] {
        assert!(MirrorView::new(fine, MirrorState::Live).is_ok(), "{fine:?}");
    }
    for bad in ["a\nb", &"a".repeat(MAX_ADDRESS + 1)] {
        assert_eq!(
            MirrorView::new(bad, MirrorState::Live),
            Err(ViewError::Address)
        );
        let kind = SignatureKind::new(SignatureKind::OPENPGP_DETACHED).expect("kind");
        assert_eq!(SignatureView::new(kind, Some(bad)), Err(ViewError::Address));
    }
}

#[test]
fn the_counts_are_bounded() {
    let file = || {
        let target = Target::parse(RPM).expect("target");
        FileView::new(name(), version("1.0.0"), target, digest('a'), 1)
    };
    let mut release = ReleaseView::new(version("1.0.0"));
    for _ in 0..MAX_FILES {
        release = release.with_file(file()).expect("room");
    }
    assert_eq!(release.clone().with_file(file()), Err(ViewError::TooMany));

    let mut mirrored = file();
    for _ in 0..MAX_MIRRORS {
        let mirror = MirrorView::new("https://example.net/f", MirrorState::Live).expect("plain");
        mirrored = mirrored.with_mirror(mirror).expect("room");
    }
    let mirror = MirrorView::new("https://example.net/f", MirrorState::Live).expect("plain");
    assert_eq!(mirrored.with_mirror(mirror), Err(ViewError::TooMany));

    let mut offer = OfferView::new(name());
    for _ in 0..MAX_RELEASES {
        offer = offer.with_release(release.clone()).expect("room");
    }
    assert_eq!(offer.with_release(release), Err(ViewError::TooMany));
}

#[test]
fn a_refusal_names_the_fact_never_the_input() {
    let secret = "secret token\n";
    for error in [
        Name::new(secret).unwrap_err(),
        Release::new(secret).unwrap_err(),
        Target::parse(secret).unwrap_err(),
        OfferView::new(name()).with_kind(secret).unwrap_err(),
        MirrorView::new(secret, MirrorState::Live).unwrap_err(),
    ] {
        assert!(!format!("{error} {error:?}").contains("secret"));
    }
}

#[test]
fn a_media_type_is_type_slash_subtype_of_plain_lower_case_and_a_file_carries_it_only_when_told() {
    for fine in [
        "application/x-rpm",
        "application/vnd.debian.binary-package",
        "application/gzip",
    ] {
        assert_eq!(MediaType::new(fine).expect(fine).as_str(), fine);
    }
    for bad in [
        "",
        "rpm",
        "application/",
        "/x-rpm",
        "Application/X-Rpm",
        "a/b;q=1",
        "a/b c",
        "a/b/c",
        &format!("a/{}", "b".repeat(100)),
    ] {
        assert_eq!(MediaType::new(bad), Err(ViewError::MediaType), "{bad:?}");
    }
    let plain = FileView::new(
        name(),
        version("1.0.0"),
        Target::parse(RPM).expect("target"),
        digest('a'),
        1,
    );
    assert!(
        plain.media_type.is_none(),
        "an offer that does not say names no format"
    );
    let told = plain.with_media_type(MediaType::new("application/x-rpm").expect("type"));
    assert_eq!(
        told.media_type.as_ref().map(MediaType::as_str),
        Some("application/x-rpm")
    );
}
