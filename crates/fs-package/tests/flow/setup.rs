//! Pattern: Test fixture – one wired flow over the test doubles and the package it is about.

use std::path::Path;
use std::sync::Arc;

use fs_core_registry::Registry;
use fs_core_value::Digest;
use fs_operator_signature_openpgp::NAME;
use fs_package::view::{FileView, MirrorState, MirrorView};
use fs_package::{
    DownloadLimits, Downloader, Fetch, OfferView, ReleaseKey, ReleaseKeys, SignatureChecks,
    SignatureTrust,
};
use sha2::{Digest as _, Sha256};
use tempfile::TempDir;

use crate::common::{RPM, file, gates, machine, offer, release, signed};
use crate::fakes::{Check, Fake, Person, World};

pub const BYTES: &[u8] = b"the package";
pub const FILE: &str = "fake://one/file";
pub const SIGNATURE: &str = "https://example.net/f.asc";

/// The SHA-256 of `bytes`.
pub fn digest_of(bytes: &[u8]) -> Digest {
    Digest::from_bytes(Sha256::digest(bytes).into())
}

pub fn mirror(url: &str, state: MirrorState) -> MirrorView {
    MirrorView::new(url, state).expect("a plain address")
}

pub fn artifact() -> FileView {
    let mut artifact = file("1.0.0", RPM, 'a');
    artifact.digest = digest_of(BYTES);
    artifact.size = BYTES.len() as u64;
    artifact.signature = Some(signed(NAME));
    artifact.mirrors = vec![mirror(FILE, MirrorState::Live)];
    artifact
}

pub fn offered(artifact: FileView) -> OfferView {
    offer(vec![release("1.0.0", vec![artifact])])
}

pub struct Setup {
    pub world: Arc<World>,
    pub fetch: Registry<dyn Fetch>,
    pub folder: TempDir,
    pub limits: DownloadLimits,
    pub checks: SignatureChecks,
    pub keys: ReleaseKeys,
    pub person: Person,
}

/// One fresh typed release key, trusted under its own fingerprint.
fn release_keys() -> ReleaseKeys {
    let (key, public) = crate::keys::fresh("release");
    ReleaseKeys::new(vec![
        ReleaseKey::new(public, &crate::keys::fingerprint(&key)).unwrap(),
    ])
}

impl Setup {
    pub fn new() -> Self {
        Self::with(Check::default())
    }

    pub fn with(mut check: Check) -> Self {
        let keys = release_keys();
        check
            .says
            .get_or_insert_with(|| keys.keys()[0].fingerprint().to_ascii_uppercase());
        let world = Arc::new(World::default());
        world.pages.lock().unwrap().extend([
            (FILE.to_owned(), BYTES.to_vec()),
            (SIGNATURE.to_owned(), b"good".to_vec()),
        ]);
        let mut fetch: Registry<dyn Fetch> = Registry::new();
        for scheme in ["fake", "https"] {
            fetch
                .register(Box::new(Fake(scheme, world.clone())))
                .unwrap();
        }
        let mut checks = SignatureChecks::new();
        checks.register(Box::new(check)).unwrap();
        Self {
            world,
            fetch,
            folder: TempDir::new().unwrap(),
            limits: DownloadLimits::default(),
            checks,
            keys,
            person: Person::default(),
        }
    }

    pub fn page(&self, url: &str, bytes: &[u8]) {
        let mut pages = self.world.pages.lock().unwrap();
        pages.insert(url.to_owned(), bytes.to_vec());
    }

    /// The checks and keys of this flow, at a fixed time.
    pub fn trust(&self) -> SignatureTrust<'_> {
        SignatureTrust {
            checks: &self.checks,
            keys: &self.keys,
            at: 1_800_000_000,
        }
    }

    pub fn downloader(&self) -> Downloader<'_> {
        Downloader {
            fetch: &self.fetch,
            folder: self.folder.path(),
            limits: self.limits,
        }
    }

    /// Judge, download, check: the reason of the first "no".
    pub fn stop(&self, offer: &OfferView) -> &'static str {
        let admitted = gates().judge(offer, &machine()).unwrap();
        let stop = self
            .downloader()
            .download(admitted, &self.person)
            .and_then(|d| d.check(&self.trust(), &self.person))
            .map(|_| ())
            .unwrap_err();
        assert!(empty(self.folder.path()), "nothing stays behind");
        stop.code()
    }

    pub fn asked(&self) -> Vec<String> {
        self.world.asked.lock().unwrap().clone()
    }
}

pub fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).unwrap().next().is_none()
}
