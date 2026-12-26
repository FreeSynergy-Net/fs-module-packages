//! Pattern: Test fixture – offers, machines and a verifier that never verifies (the gates only ask whether one exists).

use std::sync::Arc;

use fs_kernel_registry::{Keyed, Registry};
use fs_kernel_signing::{Digest, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest};
use fs_package::view::{FileView, Name, Release, ReleaseView, SignatureView, Target};
use fs_package::{Gates, Kinds, Machine, OfferView};

pub const RPM: &str = "linux-gnu+x86_64+rpm";
pub const TAR: &str = "linux-gnu+x86_64+tar-gz";

struct Never;

impl Keyed for Never {
    fn key(&self) -> &'static str {
        SignatureKind::OPENPGP_DETACHED
    }
}

impl Verifier for Never {
    fn verify(&self, _: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Err(VerifyError::Invalid)
    }
}

pub fn kinds() -> Kinds {
    Kinds::new(
        ["program", "frontend", "component", "theme"],
        ["server", "icon-theme"],
    )
}

pub fn verifiers() -> Arc<Registry<dyn Verifier>> {
    let mut verifiers: Registry<dyn Verifier> = Registry::new();
    verifiers.register(Box::new(Never)).expect("one key");
    Arc::new(verifiers)
}

pub fn gates() -> Gates {
    Gates::standard(kinds(), verifiers()).expect("different keys")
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
    let kind = SignatureKind::new(kind).expect("kind");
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
    .signed(signed(SignatureKind::OPENPGP_DETACHED))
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
