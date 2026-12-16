//! Pattern: Test double – what the flow talks to: fetch, verifier and the person watching.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_signing::{
    Digest, Fingerprint, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest,
};
use fs_package::{Fetch, FetchError, Watch};

/// What lies behind the addresses; remembers what was asked and where it was written.
#[derive(Default)]
pub struct World {
    pub pages: Mutex<BTreeMap<String, Vec<u8>>>,
    pub asked: Mutex<Vec<String>>,
}

pub struct Fake(pub &'static str, pub Arc<World>);

impl Keyed for Fake {
    fn key(&self) -> &'static str {
        self.0
    }
}

impl Fetch for Fake {
    fn fetch(
        &self,
        url: &str,
        _: u64,
        into: &mut dyn Write,
        _: &dyn Watch,
    ) -> Result<(), FetchError> {
        self.1.asked.lock().unwrap().push(url.to_owned());
        let page = self.1.pages.lock().unwrap().get(url).cloned();
        let page = page.ok_or_else(|| FetchError::Failed("not there".to_owned()))?;
        for piece in page.chunks(4) {
            // An object that does not care about a refused write: the module must still see it.
            let _ = into.write_all(piece);
        }
        Ok(())
    }
}

/// Only a name: a `Verified` takes its kind from the object that made it.
pub struct Named(&'static str);

impl Keyed for Named {
    fn key(&self) -> &'static str {
        self.0
    }
}

impl Verifier for Named {
    fn verify(&self, _: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Err(VerifyError::Invalid)
    }
}

/// Accepts the signature `good`; `then` is what it does to the file after looking at it. Faulty on request: it
/// vouches for what it wrote there (`vouch_then`) or in the name of another kind (`vouch_as`).
#[derive(Default)]
pub struct Check {
    pub then: Option<&'static [u8]>,
    pub vouch_then: bool,
    pub vouch_as: Option<&'static str>,
    /// What the verifier answers instead of a proof.
    pub refuse: Option<VerifyError>,
    pub seen: Arc<Mutex<Option<std::path::PathBuf>>>,
}

impl Keyed for Check {
    fn key(&self) -> &'static str {
        SignatureKind::OPENPGP_DETACHED
    }
}

impl Verifier for Check {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        *self.seen.lock().unwrap() = Some(request.artifact.to_owned());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(request.artifact).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600, "private file");
        }
        if let Some(no) = &self.refuse {
            return Err(no.clone());
        }
        let bytes = std::fs::read(request.artifact).unwrap();
        if Digest::of(&bytes) != *request.digest {
            return Err(VerifyError::DigestMismatch);
        }
        match request.signature {
            None => return Err(VerifyError::Missing),
            Some(b"good") => {}
            Some(_) => return Err(VerifyError::Invalid),
        }
        if let Some(other) = self.then {
            std::fs::write(request.artifact, other).unwrap();
        }
        let digest = match self.then {
            Some(other) if self.vouch_then => Digest::of(other),
            _ => request.digest.clone(),
        };
        let name = Named(self.vouch_as.unwrap_or(SignatureKind::OPENPGP_DETACHED));
        Ok(Verified::by(
            &name,
            digest,
            Fingerprint::parse(&"ab12".repeat(10)).unwrap(),
        )
        .unwrap())
    }
}

#[derive(Default)]
pub struct Person {
    pub stop: AtomicBool,
    pub stop_at_progress: bool,
    pub done: AtomicUsize,
}

impl Watch for Person {
    fn progress(&self, done: u64, _: u64) {
        self.done
            .store(usize::try_from(done).unwrap(), Ordering::SeqCst);
        if self.stop_at_progress {
            self.stop.store(true, Ordering::SeqCst);
        }
    }
    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}
