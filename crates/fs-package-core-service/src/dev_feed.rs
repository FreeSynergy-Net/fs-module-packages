//! Pattern: Test Double (named so, shipped in the service until the catalog module can be read) – the dev feed, a FAKE offer source.
//!
//! A folder `<feed>/<offer>/<version>.tar.gz`: the offer of that name has ONE release, the version is the file stem, ONE file for the
//! target `linux-gnu+x86_64+tar-gz` (the own-files kind), signed with the kind of the signature double. The hash and size of the
//! offer are measured from the file itself, so the hash check of the install proves nothing here; the real source gets the hash from
//! the catalog. No network, no catalog, no mirror.

use std::fs;
use std::path::PathBuf;

use fs_core_os::RepoId;
use fs_kernel_signing_gates::{Digest, SignatureKind};
use fs_package::OfferView;
use fs_package::view::{
    FileView, MirrorState, MirrorView, Name, Release, ReleaseView, SignatureView, Target,
};

use crate::ports::OfferSource;
use crate::signatures::KIND;

/// The target of the files the feed offers.
pub const TARGET: &str = "linux-gnu+x86_64+tar-gz";

/// The repository id the dev feed names as the source of its offers.
pub const REPOSITORY: &str = "dev-feed";

/// The dev feed below one folder.
pub struct DevFeed {
    folder: PathBuf,
}

impl DevFeed {
    /// The feed in `folder`.
    #[must_use]
    pub const fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The one file of an offer: its version (the stem) and path.
    fn file_of(&self, name: &str) -> Option<(String, PathBuf)> {
        let entries = fs::read_dir(self.folder.join(Name::new(name).ok()?.as_str())).ok()?;
        entries.filter_map(Result::ok).find_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let version = file.strip_suffix(".tar.gz")?.to_owned();
            Some((version, entry.path()))
        })
    }

    fn build(name: &str, version: &str, bytes: &[u8]) -> Option<OfferView> {
        let package = Name::new(name).ok()?;
        let release = Release::new(version).ok()?;
        let signature =
            SignatureView::new(SignatureKind::new(KIND)?, Some("dev-feed://signature")).ok()?;
        let file = FileView::new(
            package.clone(),
            release.clone(),
            Target::parse(TARGET).ok()?,
            Digest::of(bytes),
            u64::try_from(bytes.len()).ok()?,
        )
        .signed(signature)
        .with_mirror(MirrorView::new("dev-feed://file", MirrorState::Live).ok()?)
        .ok()?;
        let release = ReleaseView::new(release).with_file(file).ok()?;
        OfferView::new(package).with_release(release).ok()
    }
}

impl OfferSource for DevFeed {
    fn repository(&self) -> RepoId {
        RepoId::parse(REPOSITORY).expect("a fixed, valid repository id")
    }

    fn offer(&self, name: &str) -> Option<OfferView> {
        let (version, path) = self.file_of(name)?;
        Self::build(name, &version, &fs::read(path).ok()?)
    }

    fn bytes(&self, name: &Name, version: &Release) -> Option<Vec<u8>> {
        let (found, path) = self.file_of(name.as_str())?;
        (found == version.as_str()).then(|| fs::read(path).ok())?
    }
}
