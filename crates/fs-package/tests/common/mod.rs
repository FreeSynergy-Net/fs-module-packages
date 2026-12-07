//! Pattern: Test fixture – offers, machines and a verifier that never verifies (the gates only ask whether one exists).

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_catalogs::Line;
use fs_kernel_catalogs::registry::{Keyed, Registry};
use fs_kernel_catalogs::software::{
    Artifact, Cell, Offer, PackageName, Release, Released, SignatureRef, TargetId,
};
use fs_kernel_signing::{Digest, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest};
use fs_package::{Gates, KindHandler, ListedKind, Machine, rules};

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

pub fn kinds() -> Arc<Registry<dyn KindHandler>> {
    let mut kinds: Registry<dyn KindHandler> = Registry::new();
    for kind in ["program", "frontend", "component", "theme"] {
        kinds
            .register(Box::new(ListedKind::new(kind)))
            .expect("one key each");
    }
    Arc::new(kinds)
}

pub fn announced() -> BTreeSet<String> {
    ["server", "icon-theme"].map(String::from).into()
}

pub fn verifiers() -> Arc<Registry<dyn Verifier>> {
    let mut verifiers: Registry<dyn Verifier> = Registry::new();
    verifiers.register(Box::new(Never)).expect("one key");
    Arc::new(verifiers)
}

pub fn gates() -> Gates {
    Gates::new(rules::standard(announced(), kinds(), verifiers()).expect("five keys"))
}

pub fn machine() -> Machine {
    Machine::new(
        [RPM, TAR]
            .map(|t| TargetId::parse(t).expect("target"))
            .into(),
    )
    .with_store(version("1.0.0"))
}

pub fn version(text: &str) -> Release {
    Release::new(text).expect("version")
}

pub fn name() -> PackageName {
    PackageName::new("net.example.tool").expect("name")
}

pub fn digest(digit: char) -> Digest {
    Digest::parse(&digit.to_string().repeat(64)).expect("hex")
}

pub fn signed(kind: &str) -> SignatureRef {
    SignatureRef {
        kind: SignatureKind::new(kind).expect("kind"),
        url: Some("https://example.net/f.asc".to_owned()),
    }
}

pub fn file(release: &str, target: &str, digit: char) -> Artifact {
    Artifact {
        cell: Cell {
            package: name(),
            version: version(release),
            target: TargetId::parse(target).expect("target"),
        },
        digest: digest(digit),
        size: 1,
        installed_size: None,
        signature: Some(signed(SignatureKind::OPENPGP_DETACHED)),
        mirrors: Vec::new(),
    }
}

pub fn release(text: &str, files: Vec<Artifact>) -> Released {
    let mut released = Released::new(version(text));
    released.artifacts = files;
    released
}

pub fn offer(releases: Vec<Released>) -> Offer {
    let mut offer = Offer::new(name(), Line::default());
    offer.releases = releases;
    offer
}
