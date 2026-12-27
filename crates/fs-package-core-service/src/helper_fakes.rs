//! FAKES (feature `dev-fakes` only): the three ports of the report path with scripted answers, and a log of what the runner was given.
//! Not reachable from the shipped binary, like the other fakes.
//!
//! Pattern: Test Double – each fake answers what it was told and records its calls.

use std::ffi::OsString;
use std::sync::{Arc, Mutex, PoisonError};

use fs_core_os::{OsRefusal, PlanId, Presence};
use fs_core_value::PackageName;

use crate::helper::{Elevation, Exit, HelperRunner, NotRun, NotTrusted, PresenceCheck};

/// The argv of the Linux node, built the same way as its prompt part (a FAKE: no judged tool behind it): the prompt, the helper, the id.
#[derive(Clone, Debug)]
pub struct FixedElevation {
    /// `Err` answers the refusal of the OS part instead of an argv.
    pub answer: Result<(), NotTrusted>,
}

impl FixedElevation {
    /// Trusts the helper.
    #[must_use]
    pub const fn trusted() -> Self {
        Self { answer: Ok(()) }
    }

    /// Away with the word (for example `unknown-distro`).
    #[must_use]
    pub const fn away(word: &'static str) -> Self {
        Self {
            answer: Err(NotTrusted { word }),
        }
    }
}

impl Elevation for FixedElevation {
    fn argv(&self, plan: PlanId) -> Result<Vec<OsString>, NotTrusted> {
        self.answer.clone()?;
        Ok(vec![
            OsString::from("/usr/bin/pkexec"),
            OsString::from(crate::helper::HELPER_PATH),
            OsString::from(plan.to_hex()),
        ])
    }
}

/// A runner that gives the scripted end and keeps every argv it was given.
#[derive(Clone, Debug)]
pub struct ScriptedRunner {
    end: Result<Exit, NotRun>,
    /// Every argv given to `run`, in order.
    pub calls: Arc<Mutex<Vec<Vec<OsString>>>>,
}

impl ScriptedRunner {
    /// A runner that ends as `end`.
    #[must_use]
    pub fn ending(end: Result<Exit, NotRun>) -> Self {
        Self {
            end,
            calls: Arc::default(),
        }
    }
}

impl HelperRunner for ScriptedRunner {
    fn run(&self, argv: &[OsString]) -> Result<Exit, NotRun> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(argv.to_vec());
        self.end.clone()
    }
}

/// A presence check that gives the scripted answer.
#[derive(Clone, Debug)]
pub struct ScriptedPresence(pub Presence);

impl PresenceCheck for ScriptedPresence {
    fn presence(&self, _package: &PackageName) -> Result<Presence, OsRefusal> {
        Ok(self.0.clone())
    }
}
