//! Pattern: Facade - what the actions and pages share: the records, the offers, the OS objects, the gates and the way
//! of a file to the system. The steps that touch the system are here, once.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as SyncMutex, MutexGuard, PoisonError};

use fs_interfaces::module::{Applied, Context, Refusal};
use fs_interfaces::object::{ARG_DIGEST, ARG_VERSION, Command, PACKAGE_STATE, Presence};
use fs_kernel_catalogs::software::{Offer, PackageName};
use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_package::{
    Checked, DownloadLimits, Downloader, Fetch, Gates, Kinds, Machine, Ready, Reason, Refusals,
    Shelf, Stop,
};
use fs_types::Utc;
use tokio::sync::Mutex;

use crate::jobs::{JobId, Stoppable};
use crate::needs::Ours;
use crate::records::Records;
use crate::system::OsObject;

/// The kinds that are installed, and those only announced. Data.
const INSTALLED_KINDS: [&str; 4] = ["program", "frontend", "component", "theme"];
const ANNOUNCED_KINDS: [&str; 2] = ["server", "icon-theme"];
/// The capability names that are ours: a missing one is refused before the person is asked for a password. Data.
const OUR_PREFIXES: [&str; 2] = ["fs-", "freesynergy-"];

/// What a desk is built of (the composition root names the objects).
pub struct Parts {
    /// The records of the module.
    pub records: Records,
    /// The OS objects that fit this host, best first.
    pub systems: Vec<Arc<dyn OsObject>>,
    /// The ways of fetching, by scheme.
    pub fetch: Registry<dyn Fetch>,
    /// The signature checks.
    pub verifiers: Arc<Registry<dyn Verifier>>,
    /// Where checked bytes wait: the same shelf the OS objects ask.
    pub shelf: Shelf,
    /// The folder of the downloads.
    pub folder: PathBuf,
}

/// The shared state of the module.
pub struct Desk {
    pub(crate) records: Records,
    pub(crate) systems: Vec<Arc<dyn OsObject>>,
    fetch: Registry<dyn Fetch>,
    verifiers: Arc<Registry<dyn Verifier>>,
    gates: Gates,
    pub(crate) ours: Ours,
    shelf: Shelf,
    folder: PathBuf,
    /// The package lock: one change of the system at a time (which also bounds the checked bytes in memory).
    pub(crate) working: Mutex<()>,
    running: SyncMutex<BTreeMap<JobId, (PackageName, Stoppable)>>,
    made: AtomicU64,
}

/// Runs blocking work (network, package manager) off the module's thread.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Stop> + Send + 'static,
) -> Result<T, Stop> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| Reason::new("internal").with(&e.to_string()))?
}

/// A refusal of another object as the reason of a job.
pub(crate) fn reason(code: &'static str, from: &Refusal) -> Stop {
    Reason::new(code).with(&from.kind).with(&from.detail)
}

/// One command to one OS object, under the sender of the command that asked for it. Blocking.
fn send(on: &dyn OsObject, who: &Context, at: Utc, command: Command) -> Result<Applied, Refusal> {
    let sent = command.stamped_by_connection(who.clone(), at);
    tokio::runtime::Handle::current().block_on(on.backend().run(&sent))
}

impl Desk {
    /// The desk of these parts.
    ///
    /// # Errors
    /// `internal` when the gates cannot be put together.
    pub fn new(parts: Parts) -> Result<Arc<Self>, Refusal> {
        let kinds = Kinds::new(INSTALLED_KINDS, ANNOUNCED_KINDS);
        let gates = Gates::standard(kinds, parts.verifiers.clone())
            .map_err(|e| Refusal::of("internal", 500, &format!("{e:?}")))?;
        Ok(Arc::new(Self {
            records: parts.records,
            systems: parts.systems,
            fetch: parts.fetch,
            verifiers: parts.verifiers,
            gates,
            ours: Ours::new(OUR_PREFIXES),
            shelf: parts.shelf,
            folder: parts.folder,
            working: Mutex::new(()),
            running: SyncMutex::default(),
            made: AtomicU64::new(0),
        }))
    }

    /// The OS object under `key`: an update or removal goes to the one that HAS the package.
    pub(crate) fn system(&self, key: &str) -> Result<Arc<dyn OsObject>, Refusal> {
        let found = self.systems.iter().find(|s| s.key() == key);
        found
            .cloned()
            .ok_or_else(|| Refusal::of("unsupported", 501, "the system that has it is not here"))
    }

    /// The first OS object of this host.
    pub(crate) fn preferred(&self) -> Result<Arc<dyn OsObject>, Refusal> {
        self.systems.first().cloned().ok_or_else(|| {
            Refusal::of(
                "unsupported",
                501,
                "no-system: no package system fits this machine",
            )
        })
    }

    fn running(&self) -> MutexGuard<'_, BTreeMap<JobId, (PackageName, Stoppable)>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new running job; one per package.
    pub(crate) fn open_job(
        &self,
        package: &PackageName,
        at: Utc,
    ) -> Result<(JobId, Stoppable), Refusal> {
        let mut running = self.running();
        if running.values().any(|(name, _)| name == package) {
            return Err(Refusal::of("conflict", 409, "job-running"));
        }
        let number = self.made.fetch_add(1, Ordering::Relaxed);
        // Sorts by time; the number tells jobs of one millisecond apart.
        let id = JobId(format!("job-{:015}-{number:06}", at.millis()));
        let stop = Stoppable::new();
        running.insert(id.clone(), (package.clone(), stop.clone()));
        Ok((id, stop))
    }

    pub(crate) fn close_job(&self, id: &JobId) {
        self.running().remove(id);
    }

    /// Stops a running job, as far as the system has not got the command yet.
    pub(crate) fn stop_job(&self, id: &JobId) -> Result<(), Refusal> {
        let running = self.running();
        let (_, stop) = running
            .get(id)
            .ok_or_else(|| Refusal::of("unknown-record", 404, "no running job of this name"))?;
        if stop.stop() {
            Ok(())
        } else {
            Err(Refusal::of(
                "rejected",
                409,
                "too-late: the system is working",
            ))
        }
    }

    /// Whether the gates let this offer onto this machine.
    pub(crate) fn admits(&self, offer: &Offer, machine: &Machine) -> Result<(), Stop> {
        self.gates
            .judge(offer, machine)
            .map(|_| ())
            .map_err(|r| gated(&r))
    }

    /// From an offer to checked bytes: gates, download, check. Blocking.
    pub(crate) fn fetch(
        &self,
        offer: &Offer,
        machine: &Machine,
        stop: &Stoppable,
    ) -> Result<Checked, Stop> {
        let admitted = self.gates.judge(offer, machine).map_err(|r| gated(&r))?;
        let downloader = Downloader {
            fetch: &self.fetch,
            folder: &self.folder,
            limits: DownloadLimits::default(),
        };
        downloader
            .download(admitted, stop)?
            .check(&self.verifiers, stop)
    }

    /// The checked bytes against the offer as the catalog says it NOW, and only then onto the shelf.
    pub(crate) fn confirm(
        &self,
        checked: Checked,
        now: &Offer,
        machine: &Machine,
    ) -> Result<Ready, Stop> {
        needs_nothing(now)?;
        checked.confirm(now, &self.gates, machine, &self.shelf)
    }

    /// What the system has under the name, asked with `package.state`. A system that cannot be asked, or refuses the
    /// question, is unknown - never absent. Blocking.
    pub(crate) fn presence(
        on: &dyn OsObject,
        package: &PackageName,
        who: &Context,
        at: Utc,
    ) -> Presence {
        if !on.backend().serves(PACKAGE_STATE) {
            return Presence::Unknown;
        }
        let command = Command::new("Package", "Question", PACKAGE_STATE).on(package.as_str());
        send(on, who, at, command).map_or(Presence::Unknown, |a| Presence::answered(&a))
    }

    /// The ONLY place that builds `package.install` / `package.update`: from a [`Ready`], which it holds until the
    /// system answered. Blocking.
    #[allow(clippy::needless_pass_by_value)] // by value: a `Ready` serves once
    pub(crate) fn place(
        key: &str,
        activity: &str,
        ready: Ready,
        on: &dyn OsObject,
        who: &Context,
        at: Utc,
    ) -> Result<(), Stop> {
        let command = Command::new("Package", activity, key)
            .on(ready.package().as_str())
            .arg(ARG_VERSION, ready.version().as_str())
            .arg(ARG_DIGEST, ready.digest().as_str());
        send(on, who, at, command).map_err(|r| reason("system", &r))?;
        Ok(())
    }

    /// The way back of the SAME run (`package.restore`), sent under the sender of the install or update it undoes:
    /// `version` is the one that was active before (none: a first install, the half-installed files are taken away).
    /// A backend that does not serve it cannot go back. Blocking.
    pub(crate) fn restore(
        on: &dyn OsObject,
        package: &PackageName,
        version: Option<&str>,
        who: &Context,
        at: Utc,
    ) -> Result<(), Stop> {
        const RESTORE: &str = "package.restore";
        if !on.backend().serves(RESTORE) {
            return Err(Reason::new("restore-not-served"));
        }
        let mut command = Command::new("Package", "Restore", RESTORE).on(package.as_str());
        if let Some(version) = version {
            command = command.arg(ARG_VERSION, version);
        }
        send(on, who, at, command).map_err(|r| reason("system", &r))?;
        Ok(())
    }

    /// The way of removal, with the record of the module as the only source of the name. Blocking.
    pub(crate) fn remove(
        on: &dyn OsObject,
        package: &PackageName,
        who: &Context,
        at: Utc,
    ) -> Result<(), Stop> {
        let command = Command::new("Package", "Delete", "package.uninstall").on(package.as_str());
        send(on, who, at, command).map_err(|r| reason("system", &r))?;
        Ok(())
    }

    /// "Not while running": ONE question to the OS object that has the package. Everything but a clear `no` refuses,
    /// also a backend that cannot be asked. Blocking.
    pub(crate) fn not_running(
        on: &dyn OsObject,
        package: &PackageName,
        who: &Context,
        at: Utc,
    ) -> Result<(), Stop> {
        const RUNNING: &str = "package.running";
        if !on.backend().serves(RUNNING) {
            return Err(Reason::new("running-unknown").with("this system cannot be asked"));
        }
        let command = Command::new("Package", "Question", RUNNING).on(package.as_str());
        let answer = send(on, who, at, command).map_err(|r| reason("running-unknown", &r))?;
        // The wire edge of the contract: yes, no, unknown.
        match answer.text.as_str() {
            "no" => Ok(()),
            "yes" => Err(Reason::new("running")),
            _ => Err(Reason::new("running-unknown")),
        }
    }
}

/// The first "no" of the gates as the reason of a job.
fn gated(refusals: &Refusals) -> Stop {
    refusals.all().first().map_or_else(
        || Reason::new("refused"),
        |r| Reason::new("refused").with(&r.gate).with(r.reason.code()),
    )
}

/// A requirement of another package needs a transaction, which is not built: refused, never installed without it.
pub(crate) fn needs_nothing(offer: &Offer) -> Result<(), Stop> {
    if offer.requires.is_empty() && !offer.properties.contains_key("requires/id") {
        Ok(())
    } else {
        Err(Reason::new("requires-not-resolved"))
    }
}
