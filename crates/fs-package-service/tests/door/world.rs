//! Pattern: Test double - a pretended machine: catalog, network, signature check and package system. The command door
//! of the package system is the real one of `fs-lib-package-command`. NO test starts a program.
#![allow(clippy::struct_excessive_bools, clippy::assigning_clones)] // switches of a pretended machine

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use fs_kernel_catalogs::software::TargetId;
use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};
use fs_kernel_signing::{
    Digest, Fingerprint, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest,
};
use fs_lib_package_command::{Bounds, Native};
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
    /// The answer to `package.launchable` (`launch <path>` or `none`); `None`: nothing found.
    pub launch: Option<&'static str>,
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
    /// The signature check says no to the file of this package.
    pub bad_signature_of: Option<&'static str>,
    /// What the catalog says the program requires.
    pub wants: Vec<Want>,
    /// The other entries of the catalog, by name.
    pub others: BTreeMap<&'static str, Other>,
    /// From this read on the program requires this too.
    pub wants_more_at: Option<(usize, &'static str)>,
    /// What installed packages provide beside their own names.
    pub provided: Vec<&'static str>,
    /// What the program's file provides.
    pub provides: Vec<&'static str>,
    /// Every run of the package manager, with what it was given.
    pub runs: Vec<Vec<String>>,
    /// The commit waits until the test lets it go.
    pub hold_commit: bool,
    pub committing: bool,
    /// The first note waits until the test lets it go.
    pub hold_note: bool,
    pub noted: bool,
    /// The answer of `package.origin` in the words of the wire (`known key:...`); empty: unknown.
    pub origin: &'static str,
    /// The fingerprint the pretended signature check names; empty: the channel key (`7e57` x 10).
    pub signer: &'static str,
    /// The origin the system says from the next download on.
    pub origin_meanwhile: Option<&'static str>,
    /// How each `package.commit` ended: "done" or the refusal's detail.
    pub commits: Vec<String>,
    /// The shelf of the machine (set when the machine is built), to look at what still waits on it.
    pub shelf: Option<Shelf>,
    /// Whether the file the system read in its run was still on the shelf at that moment (`None`: no run yet).
    pub waited_during_run: Option<bool>,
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

    pub fn file(name: &str, version: &str) -> Vec<u8> {
        format!("{name}|{version}").into_bytes()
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
            if let Some(origin) = state.origin_meanwhile {
                state.origin = origin;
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
            let mut parts = url.rsplit('/');
            let version = parts.next().unwrap();
            World::file(parts.next().unwrap(), version)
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
        let state = self.0.get();
        let spoiled = state.bad_signature_of.is_some_and(|name| {
            state
                .others
                .get(name)
                .is_some_and(|o| Digest::of(&World::file(name, o.version)) == *request.digest)
        });
        if state.bad_signature || spoiled {
            return Err(VerifyError::Missing);
        }
        Verified::by(
            self,
            request.digest.clone(),
            Fingerprint::parse(&if state.signer.is_empty() {
                "7e57".repeat(10)
            } else {
                state.signer.to_owned()
            })
            .expect("a fingerprint"),
        )
        .ok_or(VerifyError::Missing)
    }
}

#[path = "entries.rs"]
mod entries;
#[path = "format.rs"]
mod format;
#[path = "kinds.rs"]
mod kinds;
#[path = "needs_fake.rs"]
mod needs_fake;
#[path = "offers.rs"]
mod offers;

pub use entries::{Other, Want};
use format::Format;
pub use kinds::{command_of, kind_of};

pub struct Machine {
    pub world: World,
    native: Native<Format>,
}

impl Machine {
    pub fn new(world: &World, shelf: &Shelf) -> Self {
        world.get().shelf = Some(shelf.clone());
        Self {
            world: world.clone(),
            native: Native::new(Format(world.clone()), Arc::new(shelf.clone())).collecting(
                Bounds {
                    packages: 8,
                    open: 8,
                    seconds: 600,
                },
            ),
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
            if sent.command().what.command == "package.launchable" {
                let mut answer = Applied::default();
                answer.text = self.world.get().launch.unwrap_or("none").into();
                return Ok(answer);
            }
            if sent.command().what.command == "package.running" {
                let mut answer = Applied::default();
                answer.text = self.world.get().running.unwrap_or("unknown").into();
                return Ok(answer);
            }
            if sent.command().what.command == "package.commit" && self.world.get().hold_commit {
                self.world.get().committing = true;
                while self.world.get().hold_commit {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            let commit = sent.command().what.command == "package.commit";
            let answer = fs_lib_package_command::run(&self.native, sent);
            if commit {
                let end = match &answer {
                    Ok(_) => "done".to_owned(),
                    Err(why) => why.detail().to_owned(),
                };
                self.world.get().commits.push(end);
            } else if sent.command().what.command == "package.install" && self.world.get().hold_note
            {
                self.world.get().noted = true;
                while self.world.get().hold_note {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            answer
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

    /// The key of the channel: the one the pretended signature check names (`Check`).
    fn channel_signer(&self) -> Option<fs_lib_package_command::Fingerprint> {
        fs_lib_package_command::Fingerprint::parse(&"7e57".repeat(10))
    }
}
