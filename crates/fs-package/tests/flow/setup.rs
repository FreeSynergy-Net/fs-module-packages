//! Pattern: Test fixture – one wired flow over the test doubles and the package it is about.

use std::path::Path;
use std::sync::Arc;

use fs_kernel_catalogs::registry::Registry;
use fs_kernel_catalogs::software::{Artifact, DestinationId, Mirror, MirrorState, Offer};
use fs_kernel_signing::{Digest, SignatureKind, Verifier};
use fs_package::{DownloadLimits, Downloader, Fetch};
use tempfile::TempDir;

use crate::common::{RPM, file, gates, machine, offer, release, signed};
use crate::fakes::{Check, Fake, Person, World};

pub const BYTES: &[u8] = b"the package";
pub const FILE: &str = "fake://one/file";
pub const SIGNATURE: &str = "https://example.net/f.asc";

pub fn mirror(url: &str, state: MirrorState) -> Mirror {
    Mirror {
        destination: DestinationId(String::new()),
        url: url.to_owned(),
        state,
    }
}

pub fn artifact() -> Artifact {
    let mut artifact = file("1.0.0", RPM, 'a');
    artifact.digest = Digest::of(BYTES);
    artifact.size = BYTES.len() as u64;
    artifact.signature = Some(signed(SignatureKind::OPENPGP_DETACHED));
    artifact.mirrors = vec![mirror(FILE, MirrorState::Live)];
    artifact
}

pub fn offered(artifact: Artifact) -> Offer {
    offer(vec![release("1.0.0", vec![artifact])])
}

pub struct Setup {
    pub world: Arc<World>,
    pub fetch: Registry<dyn Fetch>,
    pub folder: TempDir,
    pub limits: DownloadLimits,
    pub verifiers: Registry<dyn Verifier>,
    pub person: Person,
}

impl Setup {
    pub fn new() -> Self {
        Self::with(Check::default())
    }

    pub fn with(check: Check) -> Self {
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
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(check)).unwrap();
        Self {
            world,
            fetch,
            folder: TempDir::new().unwrap(),
            limits: DownloadLimits::default(),
            verifiers,
            person: Person::default(),
        }
    }

    pub fn page(&self, url: &str, bytes: &[u8]) {
        let mut pages = self.world.pages.lock().unwrap();
        pages.insert(url.to_owned(), bytes.to_vec());
    }

    pub fn downloader(&self) -> Downloader<'_> {
        Downloader {
            fetch: &self.fetch,
            folder: self.folder.path(),
            limits: self.limits,
        }
    }

    /// Judge, download, check: the reason of the first "no".
    pub fn stop(&self, offer: &Offer) -> &'static str {
        let admitted = gates().judge(offer, &machine()).unwrap();
        let stop = self
            .downloader()
            .download(admitted, &self.person)
            .and_then(|d| d.check(&self.verifiers, &self.person))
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
