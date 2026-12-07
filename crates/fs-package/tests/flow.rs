//! The way from the admission to the shelf, with a fake fetch and a fake verifier: no network, nothing installed.

mod common;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::{RPM, file, gates, machine, offer, release, signed};
use fs_kernel_catalogs::registry::{Keyed, Registry};
use fs_kernel_catalogs::software::{Artifact, DestinationId, Mirror, MirrorState, Offer};
use fs_kernel_signing::{
    Digest, SignatureKind, Stage, Verified, Verifier, VerifyError, VerifyRequest,
};
use fs_package::{
    DownloadLimits, Downloader, Fetch, FetchError, Machine, Shelf, ShelfLimits, Watch,
};
use tempfile::TempDir;

const BYTES: &[u8] = b"the package";
const FILE: &str = "fake://one/file";
const SIGNATURE: &str = "https://example.net/f.asc";

/// What lies behind the addresses; remembers what was asked and where it was written.
#[derive(Default)]
struct World {
    pages: Mutex<BTreeMap<String, Vec<u8>>>,
    asked: Mutex<Vec<String>>,
}

struct Fake(&'static str, Arc<World>);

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
struct Named(&'static str);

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
struct Check {
    then: Option<&'static [u8]>,
    vouch_then: bool,
    vouch_as: Option<&'static str>,
    seen: Arc<Mutex<Option<std::path::PathBuf>>>,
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
        Ok(Verified::by(&name, digest, "AB12".to_owned()).unwrap())
    }
}

#[derive(Default)]
struct Person {
    stop: AtomicBool,
    stop_at_progress: bool,
    done: AtomicUsize,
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

fn mirror(url: &str, state: MirrorState) -> Mirror {
    Mirror {
        destination: DestinationId(String::new()),
        url: url.to_owned(),
        state,
    }
}

fn artifact() -> Artifact {
    let mut artifact = file("1.0.0", RPM, 'a');
    artifact.digest = Digest::of(BYTES);
    artifact.size = BYTES.len() as u64;
    artifact.signature = Some(signed(SignatureKind::OPENPGP_DETACHED));
    artifact.mirrors = vec![mirror(FILE, MirrorState::Live)];
    artifact
}

fn offered(artifact: Artifact) -> Offer {
    offer(vec![release("1.0.0", vec![artifact])])
}

struct Setup {
    world: Arc<World>,
    fetch: Registry<dyn Fetch>,
    folder: TempDir,
    limits: DownloadLimits,
    verifiers: Registry<dyn Verifier>,
    person: Person,
}

impl Setup {
    fn new() -> Self {
        Self::with(Check::default())
    }

    fn with(check: Check) -> Self {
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

    fn page(&self, url: &str, bytes: &[u8]) {
        let mut pages = self.world.pages.lock().unwrap();
        pages.insert(url.to_owned(), bytes.to_vec());
    }

    fn downloader(&self) -> Downloader<'_> {
        Downloader {
            fetch: &self.fetch,
            folder: self.folder.path(),
            limits: self.limits,
        }
    }

    /// Judge, download, check: the reason of the first "no".
    fn stop(&self, offer: &Offer) -> &'static str {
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

    fn asked(&self) -> Vec<String> {
        self.world.asked.lock().unwrap().clone()
    }
}

fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).unwrap().next().is_none()
}

#[test]
fn the_checked_bytes_reach_the_shelf_and_leave_with_the_guard() {
    let setup = Setup::new();
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let shelf = Shelf::new(ShelfLimits::default());
    let admitted = gates.judge(&offer, &machine).unwrap();
    let downloaded = setup
        .downloader()
        .download(admitted, &setup.person)
        .unwrap();
    assert_eq!(setup.person.done.load(Ordering::SeqCst), BYTES.len());
    let checked = downloaded.check(&setup.verifiers, &setup.person).unwrap();
    assert!(empty(setup.folder.path()));
    let digest = Digest::of(BYTES);
    assert!(
        shelf.staged(&digest).is_none(),
        "not before the confirmation"
    );

    let ready = checked.confirm(&offer, &gates, &machine, &shelf).unwrap();
    assert_eq!(ready.digest(), &digest);
    assert_eq!(ready.signer(), "AB12");
    assert_eq!(ready.version().as_str(), "1.0.0");
    let staged = shelf.clone().staged(&digest).unwrap();
    assert_eq!(staged.bytes(), BYTES);
    assert!(!staged.withdrawn());
    drop(ready);
    assert!(staged.withdrawn());
    assert!(shelf.staged(&digest).is_none());
}

#[test]
fn a_cancelled_guard_gives_nothing_out() {
    let setup = Setup::new();
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let shelf = Shelf::default();
    let admitted = gates.judge(&offer, &machine).unwrap();
    let ready = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.verifiers, &setup.person))
        .and_then(|c| c.confirm(&offer, &gates, &machine, &shelf))
        .unwrap();
    let staged = shelf.staged(&Digest::of(BYTES)).unwrap();
    ready.held().cancel();
    assert!(staged.withdrawn());
    assert!(shelf.staged(&Digest::of(BYTES)).is_none());
}

/// `confirm` against the catalog as `now`, on a shelf with these limits.
fn confirm(now: &Offer, shelf: &Shelf) -> Result<fs_package::Ready, fs_package::Stop> {
    let setup = Setup::new();
    let (then, gates, machine) = (offered(artifact()), gates(), machine());
    let admitted = gates.judge(&then, &machine).unwrap();
    setup
        .downloader()
        .download(admitted, &setup.person)?
        .check(&setup.verifiers, &setup.person)?
        .confirm(now, &gates, &machine, shelf)
}

#[test]
fn the_current_catalog_is_judged_again_before_anything_is_staged() {
    let withdrawn = offer(vec![release("1.0.0", Vec::new())]);
    let mut coming_soon = offered(artifact());
    coming_soon
        .properties
        .insert("fs:kind".to_owned(), "server".to_owned());
    let newer = {
        let mut next = artifact();
        next.cell.version = common::version("1.0.1");
        offer(vec![release("1.0.1", vec![next])])
    };
    let rebuilt = offered({
        let mut other = artifact();
        other.digest = common::digest('b');
        other
    });
    let resigned = offered({
        let mut other = artifact();
        other.signature = other.signature.map(|mut s| {
            s.url = Some("https://example.net/other.asc".to_owned());
            s
        });
        other
    });
    for now in [withdrawn, coming_soon, newer, rebuilt, resigned] {
        let shelf = Shelf::default();
        let stop = confirm(&now, &shelf).unwrap_err();
        assert_eq!(stop.code(), "catalog-changed", "{now:?}");
        assert!(shelf.staged(&Digest::of(BYTES)).is_none());
    }
}

#[test]
fn the_shelf_is_bounded_and_holds_one_guard_per_hash() {
    let now = offered(artifact());
    for limits in [
        ShelfLimits {
            files: 0,
            bytes: 1000,
        },
        ShelfLimits {
            files: 1,
            bytes: BYTES.len() as u64 - 1,
        },
    ] {
        let stop = confirm(&now, &Shelf::new(limits)).unwrap_err();
        assert_eq!(stop.code(), "stage-full");
    }
    let shelf = Shelf::new(ShelfLimits {
        files: 2,
        bytes: 1000,
    });
    let first = confirm(&now, &shelf).unwrap();
    assert_eq!(confirm(&now, &shelf).unwrap_err().code(), "already-staged");
    assert!(
        shelf.staged(first.digest()).is_some(),
        "the first one stays"
    );
}

#[test]
fn without_a_live_mirror_nothing_is_asked_for() {
    for mirrors in [
        Vec::new(),
        vec![mirror(FILE, MirrorState::Pending)],
        vec![mirror(FILE, MirrorState::Rejected)],
        vec![mirror("", MirrorState::Live)],
        vec![mirror("/etc/passwd", MirrorState::Live)],
        vec![mirror("fake://", MirrorState::Live)],
        vec![mirror("ftp://one/file", MirrorState::Live)],
    ] {
        let setup = Setup::new();
        let mut artifact = artifact();
        artifact.mirrors = mirrors;
        assert_eq!(setup.stop(&offered(artifact)), "no-mirror");
        assert_eq!(setup.asked(), Vec::<String>::new());
    }
}

#[test]
fn a_detached_signature_without_a_usable_address_ends_closed() {
    let setup = Setup::new();
    let mut without = artifact();
    without.signature = without.signature.map(|mut s| {
        s.url = None;
        s
    });
    assert_eq!(setup.stop(&offered(without)), "signature-missing");

    let mut nowhere = artifact();
    nowhere.signature = nowhere.signature.map(|mut s| {
        s.url = Some("f.asc".to_owned());
        s
    });
    assert_eq!(setup.stop(&offered(nowhere)), "signature-unfetched");
}

#[test]
fn a_file_for_any_machine_is_closed_unless_the_machine_names_it() {
    let mut anywhere = artifact();
    anywhere.cell.target = fs_kernel_catalogs::software::TargetId::parse("any+any+rpm").unwrap();
    let offer = offered(anywhere);
    let refused = gates().judge(&offer, &machine()).unwrap_err();
    assert_eq!(refused.all()[0].reason.code(), "no-file-for-this-machine");

    // Named by the machine it takes the same way and the same checks.
    let setup = Setup::new();
    setup.page(SIGNATURE, b"forged");
    let any = Machine::new(vec![offer.releases[0].artifacts[0].cell.target.clone()]);
    let admitted = gates().judge(&offer, &any).unwrap();
    let stop = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.verifiers, &setup.person))
        .unwrap_err();
    assert_eq!(stop.code(), "signature-invalid");
}

#[test]
fn limits_hold_before_and_while_reading() {
    let mut setup = Setup::new();
    setup.limits.file = BYTES.len() as u64 - 1;
    assert_eq!(setup.stop(&offered(artifact())), "too-large");
    assert_eq!(setup.asked(), Vec::<String>::new());

    let setup = Setup::new();
    setup.page(FILE, b"the package and much more");
    assert_eq!(setup.stop(&offered(artifact())), "fetch-failed");
    setup.page(FILE, b"short");
    assert_eq!(setup.stop(&offered(artifact())), "size-mismatch");

    let mut setup = Setup::new();
    setup.limits.signature = 3;
    assert_eq!(setup.stop(&offered(artifact())), "signature-unfetched");
}

#[test]
fn a_failing_mirror_gives_way_to_the_next() {
    let setup = Setup::new();
    let mut two = artifact();
    two.mirrors
        .insert(0, mirror("fake://gone", MirrorState::Live));
    let offer = offered(two);
    let admitted = gates().judge(&offer, &machine()).unwrap();
    let downloaded = setup.downloader().download(admitted, &setup.person);
    assert!(downloaded.is_ok());
    assert_eq!(setup.asked(), ["fake://gone", FILE, SIGNATURE]);
}

#[test]
fn a_stop_of_the_person_ends_the_download() {
    let mut setup = Setup::new();
    setup.person.stop_at_progress = true;
    assert_eq!(setup.stop(&offered(artifact())), "cancelled");
    assert_eq!(setup.asked(), [FILE]);
}

#[test]
fn other_bytes_and_other_kinds_are_refused() {
    let setup = Setup::new();
    setup.page(FILE, b"The Package");
    assert_eq!(setup.stop(&offered(artifact())), "digest-mismatch");

    let mut setup = Setup::new();
    setup.verifiers = Registry::new();
    assert_eq!(setup.stop(&offered(artifact())), "signature-kind-unknown");
}

#[test]
fn bytes_changed_after_the_verifier_looked_are_never_staged() {
    for other in [&b"The Package"[..], b"the package and more"] {
        let check = Check {
            then: Some(other),
            ..Check::default()
        };
        let seen = check.seen.clone();
        let setup = Setup::with(check);
        assert_eq!(setup.stop(&offered(artifact())), "digest-mismatch");
        assert!(!seen.lock().unwrap().as_ref().unwrap().exists());
    }
}

#[test]
fn a_proof_about_something_else_stages_nothing() {
    // Other bytes of the same size, put in place and vouched for: they match their own proof, not the admission.
    let other_bytes = Check {
        then: Some(b"The Package"),
        vouch_then: true,
        ..Check::default()
    };
    let other_kind = Check {
        vouch_as: Some(SignatureKind::AUTHENTICODE),
        ..Check::default()
    };
    for check in [other_bytes, other_kind] {
        let setup = Setup::with(check);
        let (offer, gates, machine) = (offered(artifact()), gates(), machine());
        let shelf = Shelf::default();
        let admitted = gates.judge(&offer, &machine).unwrap();
        let stop = setup
            .downloader()
            .download(admitted, &setup.person)
            .and_then(|d| d.check(&setup.verifiers, &setup.person))
            .and_then(|c| c.confirm(&offer, &gates, &machine, &shelf))
            .unwrap_err();
        assert_eq!(stop.code(), "check-failed");
        assert!(shelf.staged(&Digest::of(BYTES)).is_none());
        assert!(shelf.staged(&Digest::of(b"The Package")).is_none());
        assert!(empty(setup.folder.path()));
    }
}
