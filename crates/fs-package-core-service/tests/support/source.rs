//! The offer of a row: a fixed `OfferView` built here and the bytes behind it.
//!
//! Pattern: Test Double (fake) – the offer source of the rows; no catalog, no feed folder.

use fs_core_value::{CheckedName as _, Digest, KindKey};
use fs_package::OfferView;
use fs_package::view::{
    FileView, MirrorState, MirrorView, Name, Release, ReleaseView, SignatureView, Target,
};
use fs_package_core_service::ports::OfferSource;
use sha2::{Digest as _, Sha256};

/// One offer and its bytes.
pub struct Fixed {
    pub offer: OfferView,
    pub bytes: Vec<u8>,
}

impl OfferSource for Fixed {
    fn offer(&self, name: &str) -> Option<OfferView> {
        (self.offer.name.as_str() == name).then(|| self.offer.clone())
    }

    fn bytes(&self, _name: &Name, _version: &Release) -> Option<Vec<u8>> {
        Some(self.bytes.clone())
    }

    fn signature(&self, _name: &Name, _version: &Release) -> Option<Vec<u8>> {
        None
    }
}

/// The SHA-256 of `bytes`.
pub fn digest_of(bytes: &[u8]) -> Digest {
    Digest::from_bytes(Sha256::digest(bytes).into())
}

/// The offer `name` at version `1.0.0` of the kind `kind`, with the hash `digest` (the right one when `None`).
pub fn offer_of(name: &str, kind: Option<&str>, bytes: &[u8], digest: Option<Digest>) -> OfferView {
    let package = Name::new(name).unwrap();
    let release = Release::new("1.0.0").unwrap();
    let signature = SignatureView::new(
        KindKey::parse("openpgp-detached").unwrap(),
        Some("fixed://signature"),
    )
    .unwrap();
    let file = FileView::new(
        package.clone(),
        release.clone(),
        Target::parse("linux-gnu+x86_64+tar-gz").unwrap(),
        digest.unwrap_or_else(|| digest_of(bytes)),
        bytes.len() as u64,
    )
    .signed(signature)
    .with_mirror(MirrorView::new("fixed://file", MirrorState::Live).unwrap())
    .unwrap();
    let offer = OfferView::new(package)
        .with_release(ReleaseView::new(release).with_file(file).unwrap())
        .unwrap();
    match kind {
        Some(kind) => offer.with_kind(kind).unwrap(),
        None => offer,
    }
}

/// A gzip tar of the named entries (file names with their text), every file `755`.
pub fn tar_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut builder = tar::Builder::new(enc);
    for (path, content) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, path, content.as_bytes())
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    raw
}
