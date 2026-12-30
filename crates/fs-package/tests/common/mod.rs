//! Pattern: Test fixture – offers, machines and a signature check that never says yes (the gates only ask whether one exists).

// Each row file uses a part of the fixture.
#![allow(dead_code)]

use std::sync::Arc;

use fs_core_operators::{Operator, Outcome};
use fs_core_value::{CheckedName as _, Digest, KindKey};
use fs_operator_signature_openpgp::{Fingerprint, NAME, SignatureClaim};
use fs_package::view::{FileView, Name, Release, ReleaseView, SignatureView, Target};
use fs_package::{Gates, Kinds, Machine, OfferView, SignatureChecks};

pub const RPM: &str = "linux-gnu+x86_64+rpm";
pub const TAR: &str = "linux-gnu+x86_64+tar-gz";

struct Never;

impl Operator for Never {
    type Input = SignatureClaim;
    type Yes = Fingerprint;

    fn name(&self) -> &str {
        NAME
    }

    fn version(&self) -> u32 {
        1
    }

    fn decide(&self, _: &SignatureClaim) -> Outcome<Fingerprint> {
        Outcome::no(NAME, "signature-invalid")
    }
}

pub fn kinds() -> Kinds {
    Kinds::new(
        ["program", "frontend", "component", "theme"],
        ["server", "icon-theme"],
    )
}

pub fn checks() -> Arc<SignatureChecks> {
    let mut checks = SignatureChecks::new();
    checks.register(Box::new(Never)).expect("one key");
    Arc::new(checks)
}

pub fn gates() -> Gates {
    Gates::standard(kinds(), checks()).expect("different keys")
}

pub fn machine() -> Machine {
    Machine::new([RPM, TAR].map(|t| Target::parse(t).expect("target")).into())
        .with_store(version("1.0.0"))
}

pub fn version(text: &str) -> Release {
    Release::new(text).expect("version")
}

pub fn name() -> Name {
    Name::new("net.example.tool").expect("name")
}

pub fn digest(digit: char) -> Digest {
    Digest::parse(&digit.to_string().repeat(64)).expect("hex")
}

pub fn signed(kind: &str) -> SignatureView {
    let kind = KindKey::parse(kind).expect("kind");
    SignatureView::new(kind, Some("https://example.net/f.asc")).expect("signature")
}

pub fn file(release: &str, target: &str, digit: char) -> FileView {
    FileView::new(
        name(),
        version(release),
        Target::parse(target).expect("target"),
        digest(digit),
        1,
    )
    .signed(signed(NAME))
}

pub fn release(text: &str, files: Vec<FileView>) -> ReleaseView {
    files
        .into_iter()
        .fold(ReleaseView::new(version(text)), |release, file| {
            release.with_file(file).expect("few files")
        })
}

pub fn offer(releases: Vec<ReleaseView>) -> OfferView {
    releases
        .into_iter()
        .fold(OfferView::new(name()), |offer, release| {
            offer.with_release(release).expect("few releases")
        })
}
