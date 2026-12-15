//! Pattern: Test double - a pretended machine: catalog, network, signature check and package system. The command door
//! of the package system is the real one of `fs-lib-package-command`. NO test starts a program.
#![allow(clippy::struct_excessive_bools, clippy::assigning_clones)] // switches of a pretended machine

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};
use fs_kernel_catalogs::software::{
    Artifact, Cell, DestinationId, Mirror, MirrorState, Offer, OfferRef, OfferReply, Offered,
    Offers, OrderKey, PackageName, Provenance, Release, Released, SignatureRef, TargetId,
    TrustName, Version,
};
use fs_kernel_catalogs::{Line, Seen, SourceId};
use fs_kernel_signing::{Digest, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest};
use fs_lib_package_command::{Native, Prepared, State, SystemFormat};
use fs_package::{Fetch, FetchError, Shelf, Watch};
use fs_package_service::OsObject;

pub const NAME: &str = "tool";
const TARGET: &str = "linux-gnu+x86_64+rpm";
pub const SIGNATURE: &str = "https://example.org/tool.asc";

#[derive(Default)]
pub struct Facts {
    /// What the pretended system has: name -> version.
    pub installed: BTreeMap<String, String>,
    /// Every change the system made.
    pub changes: Vec<String>,
    /// The answer to `package.running`; `None`: the backend does not serve it.
    pub running: Option<&'static str>,
    /// The version the catalog offers.
    pub offered: String,
    /// How often the offer was read.
    pub reads: usize,
    /// From this read on the catalog offers this version.
    pub changes_at: Option<(usize, &'static str)>,
    /// A requirement the offer names.
    pub requires: bool,
    /// The program is started while the next file is downloaded.
    pub started_meanwhile: bool,
    /// The system cannot say what it has.
    pub unknown: bool,
    /// From the next download on the system cannot say what it has.
    pub unknown_meanwhile: bool,
    /// Somebody else installs this version while the next file is downloaded.
    pub installed_meanwhile: Option<&'static str>,
    /// The network waits for the stop of the person.
    pub slow: bool,
    /// What the next file requires, and how often that was asked (`needs_fake.rs`).
    pub needs: Vec<&'static str>,
    pub asked: usize,
    /// The signature check says no.
    pub bad_signature: bool,
}

#[derive(Clone, Default)]
pub struct World(Arc<Mutex<Facts>>);

impl World {
    pub fn new(offered: &str) -> Self {
        let world = Self::default();
        world.get().offered = offered.to_owned();
        world.get().running = Some("no");
        world
    }

    pub fn get(&self) -> MutexGuard<'_, Facts> {
        self.0.lock().unwrap()
    }

    pub fn file(version: &str) -> Vec<u8> {
        format!("{NAME}|{version}").into_bytes()
    }
}

impl Offers for World {
    fn offer<'a>(&'a self, asked: &'a OfferRef) -> OfferReply<'a> {
        let name = asked.package();
        let mut state = self.get();
        state.reads += 1;
        if let Some((from, version)) = state.changes_at
            && state.reads >= from
        {
            version.clone_into(&mut state.offered);
        }
        let version = Release::new(&state.offered).unwrap();
        let bytes = Self::file(&state.offered);
        let artifact = Artifact {
            cell: Cell {
                package: name.clone(),
                version: version.clone(),
                target: TargetId::parse(TARGET).unwrap(),
            },
            digest: Digest::of(&bytes),
            size: bytes.len() as u64,
            installed_size: None,
            signature: Some(SignatureRef {
                kind: SignatureKind::new(SignatureKind::OPENPGP_DETACHED).unwrap(),
                url: Some(SIGNATURE.to_owned()),
            }),
            mirrors: vec![Mirror {
                destination: DestinationId(String::new()),
                url: format!("https://example.org/{}", state.offered),
                state: MirrorState::Live,
            }],
        };
        let mut release = Released::new(version);
        release.artifacts = vec![artifact];
        let mut offer = Offer::new(name.clone(), Line::default());
        offer.releases = vec![release];
        if state.requires {
            offer
                .properties
                .insert("requires/id".to_owned(), "other".to_owned());
        }
        let source = SourceId("reference".to_owned());
        let accepted = Seen {
            serial: 1,
            digest: Digest::of(b"catalog"),
        };
        let vouched = vec![TrustName::new("test").unwrap()];
        let from = Provenance::new(source, accepted, vouched);
        let offered = Offered::new(offer, OrderKey::new("appstream").unwrap(), from);
        Box::pin(std::future::ready(Ok(offered)))
    }
}

pub struct Net(pub World);

impl Keyed for Net {
    fn key(&self) -> &'static str {
        "https"
    }
}

impl Fetch for Net {
    fn fetch(
        &self,
        url: &str,
        _: u64,
        into: &mut dyn Write,
        watch: &dyn Watch,
    ) -> Result<(), FetchError> {
        {
            let mut state = self.0.get();
            if state.started_meanwhile {
                state.running = Some("yes");
            }
            if state.unknown_meanwhile {
                state.unknown = true;
            }
            if let Some(version) = state.installed_meanwhile {
                state.installed.insert(NAME.into(), version.into());
            }
        }
        if self.0.get().slow {
            for _ in 0..1000 {
                if watch.cancelled() {
                    return Err(FetchError::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let bytes = if url == SIGNATURE {
            b"good".to_vec()
        } else {
            World::file(url.rsplit('/').next().unwrap())
        };
        into.write_all(&bytes)
            .map_err(|e| FetchError::Failed(e.to_string()))
    }
}

pub struct Check(pub World);

impl Keyed for Check {
    fn key(&self) -> &'static str {
        SignatureKind::OPENPGP_DETACHED
    }
}

impl Verifier for Check {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        if self.0.get().bad_signature {
            return Err(VerifyError::Missing);
        }
        Verified::by(self, request.digest.clone(), "TEST".into()).ok_or(VerifyError::Missing)
    }
}

struct Format(World);

struct File(World, String);

impl Prepared for File {
    fn holds(&self) -> Result<(String, Option<Version>), Refusal> {
        let (name, version) = self.1.split_once('|').unwrap();
        Ok((name.to_owned(), Version::parse(version)))
    }

    fn install(&self) -> Result<(), Refusal> {
        let (name, version) = self.1.split_once('|').unwrap();
        let mut state = self.0.get();
        state.installed.insert(name.into(), version.into());
        state.changes.push(format!("install {name} {version}"));
        Ok(())
    }
}

impl SystemFormat for Format {
    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        let facts = self.0.get();
        if facts.unknown {
            return Err(Refusal::of("internal", 500, "cannot be asked"));
        }
        Ok(facts
            .installed
            .get(name.as_str())
            .map_or(State::Absent, |v| State::Present(Version::parse(v))))
    }

    fn prepare<'a>(
        &'a self,
        _: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, Refusal> {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        Ok(Box::new(File(self.0.clone(), text)))
    }

    fn remove(&self, name: &PackageName) -> Result<(), Refusal> {
        let mut state = self.0.get();
        state.installed.remove(name.as_str());
        state.changes.push(format!("remove {}", name.as_str()));
        Ok(())
    }
}

#[path = "needs_fake.rs"]
mod needs_fake;

pub struct Machine {
    pub world: World,
    native: Native<Format>,
}

impl Machine {
    pub fn new(world: &World, shelf: &Shelf) -> Self {
        Self {
            world: world.clone(),
            native: Native::new(Format(world.clone()), Arc::new(shelf.clone())),
        }
    }
}

impl Keyed for Machine {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

impl OsBackend for Machine {
    fn fits(&self, _: &Host) -> bool {
        true
    }

    fn serves(&self, key: &str) -> bool {
        fs_lib_package_command::serves(key)
            || (key == "package.running" && self.world.get().running.is_some())
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            if sent.command().what.command == "package.running" {
                let mut answer = Applied::default();
                answer.text = self.world.get().running.unwrap_or("unknown").into();
                return Ok(answer);
            }
            fs_lib_package_command::run(&self.native, sent)
        })
    }
}

impl OsObject for Machine {
    fn backend(&self) -> &dyn OsBackend {
        self
    }

    fn targets(&self) -> Vec<TargetId> {
        vec![TargetId::parse(TARGET).unwrap()]
    }

    fn requirements(&self) -> Option<&dyn fs_os_rpm::Requirements> {
        Some(self)
    }
}
