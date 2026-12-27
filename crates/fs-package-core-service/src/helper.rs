//! Pattern: Port + Template Method – the report path of an install by plan. After the plan is written (and signed by the person) the
//! service runs the elevated install helper and finishes the job: the argv comes from the OS part (the helper judged as a trusted tool,
//! then the one command line of the prompt, nothing else), the helper answers ONLY exit 0 or not (its reasons go to its own root audit
//! file, which this crate never reads), and the package system is asked, read-only, whether the named version is really there. Only
//! then the install counts; every other end is a typed refusal and writes no record.
//!
//! The helper's exit code alone is never believed: an exit 0 with the package absent, unreadable or in another version is a refusal.

use std::ffi::OsString;
use std::path::Path;

use fs_core_os::{ElevatedCommand, OsRefusal, PlanId, Presence, this_node};
use fs_core_value::{CheckedName as _, PackageName};

use crate::installer::Refused;

/// The install helper, by its absolute path (the node judges it as a trusted tool; a path off its list is refused).
pub const HELPER_PATH: &str = "/usr/bin/fs-install-helper";

/// The helper (or the prompt) is not available as a trusted program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotTrusted {
    /// The closed code word of the OS part (`unknown-distro`, `not-trusted`, `no-elevation`, ...).
    pub word: &'static str,
}

/// Where the command line of one elevated run comes from.
pub trait Elevation: Send + Sync {
    /// The argv that runs the install helper for the plan `plan` through the prompt: the prompt program, the helper, the plan id; no
    /// other argument.
    ///
    /// # Errors
    /// [`NotTrusted`] when the node does not trust the helper (an unknown distro answers `Away`) or cannot ask for rights.
    fn argv(&self, plan: PlanId) -> Result<Vec<OsString>, NotTrusted>;
}

/// The real source: the OS part of this machine judges the helper, then builds the one command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemElevation;

impl Elevation for SystemElevation {
    fn argv(&self, plan: PlanId) -> Result<Vec<OsString>, NotTrusted> {
        let node = this_node();
        let tool = node
            .trusted_program()
            .trust_tool(Path::new(HELPER_PATH))
            .map_err(|no| NotTrusted { word: no.code() })?;
        node.privilege()
            .argv_for(&ElevatedCommand::new(&tool, plan))
            .map_err(|no| NotTrusted { word: no.code() })
    }
}

/// How the helper's run ended: exit 0, or anything else (a code, a signal). No result record exists to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Exit code 0.
    Success,
    /// Any other end.
    Failure,
}

/// The run did not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRun {
    /// The closed code word (`empty-argv`, `spawn-failed`).
    pub code: &'static str,
}

/// Runs one argv.
pub trait HelperRunner: Send + Sync {
    /// Runs `argv` (the first item is the program) and waits for its end.
    ///
    /// # Errors
    /// [`NotRun`] when the program could not be started.
    fn run(&self, argv: &[OsString]) -> Result<Exit, NotRun>;
}

/// The real runner: spawns the argv itself, no shell; the helper's one fixed stderr line reaches the service's own error output.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpawnRunner;

impl HelperRunner for SpawnRunner {
    fn run(&self, argv: &[OsString]) -> Result<Exit, NotRun> {
        let (program, arguments) = argv.split_first().ok_or(NotRun { code: "empty-argv" })?;
        let status = std::process::Command::new(program)
            .args(arguments)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .status()
            .map_err(|_| NotRun {
                code: "spawn-failed",
            })?;
        Ok(if status.success() {
            Exit::Success
        } else {
            Exit::Failure
        })
    }
}

/// Asks the package system what it has under a name, read-only, as the person.
pub trait PresenceCheck: Send + Sync {
    /// What the system has under `package`.
    ///
    /// # Errors
    /// The system cannot be asked.
    fn presence(&self, package: &PackageName) -> Result<Presence, OsRefusal>;
}

/// The report path: elevation, runner and presence check together.
pub struct HelperFinish {
    elevation: Box<dyn Elevation>,
    runner: Box<dyn HelperRunner>,
    presence: Box<dyn PresenceCheck>,
}

impl HelperFinish {
    /// The report path over its three ports.
    #[must_use]
    pub fn new(
        elevation: Box<dyn Elevation>,
        runner: Box<dyn HelperRunner>,
        presence: Box<dyn PresenceCheck>,
    ) -> Self {
        Self {
            elevation,
            runner,
            presence,
        }
    }

    /// Runs the helper for `plan` and proves the result: `Ok` only when the helper ended with exit 0 AND the system names exactly
    /// `version` under `package`.
    ///
    /// # Errors
    /// [`Refused`]: `helper-not-trusted` (detail: the word of the OS part; the helper never ran), `helper-not-run` (the spawn failed),
    /// `helper-refused` (any end but exit 0), `presence-absent`, `presence-unknown` (the system cannot say, or says it has several
    /// versions), `presence-other-version` (detail: the version found).
    pub fn finish(&self, package: &str, version: &str, plan: PlanId) -> Result<(), Refused> {
        let argv = self
            .elevation
            .argv(plan)
            .map_err(|no| Refused::with("helper-not-trusted", no.word.to_owned()))?;
        match self.runner.run(&argv) {
            Ok(Exit::Success) => {}
            Ok(Exit::Failure) => return Err(Refused::new("helper-refused")),
            Err(no) => return Err(Refused::with("helper-not-run", no.code.to_owned())),
        }
        let name = PackageName::parse(package)
            .map_err(|_| Refused::with("presence-unknown", "bad-name".to_owned()))?;
        match self.presence.presence(&name) {
            Ok(Presence::Present(found)) if found.as_str() == version => Ok(()),
            Ok(Presence::Present(found)) => Err(Refused::with(
                "presence-other-version",
                found.as_str().to_owned(),
            )),
            Ok(Presence::Absent) => Err(Refused::new("presence-absent")),
            Ok(_) => Err(Refused::new("presence-unknown")),
            Err(no) => Err(Refused::with("presence-unknown", no.code().to_owned())),
        }
    }
}
