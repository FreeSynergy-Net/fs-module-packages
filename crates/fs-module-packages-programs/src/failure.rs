//! How a job of the push ends when it does not succeed, and what the person is shown.
//!
//! Pattern: Value Object (a closed set of causes; each one says what state the job left behind).
use std::time::SystemTime;

use crate::{Owner, Reason, StoreFault, SystemFault};

/// Why a job failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cause {
    /// The system install or the signature check failed: nothing was told to the workflow host.
    System(SystemFault),
    /// The workflow host refused (a definite answer): the install was rolled back with nothing journalled, or the uninstall kept
    /// the package installed.
    Refused(Reason),
    /// The workflow host did not answer within the time box: an install was undone (the withdraw was accepted, nothing is
    /// journalled), an uninstall kept the package installed.
    Unreachable,
    /// The workflow host did not answer the undo either: one withdraw is journalled and the files are gone.
    WithdrawPending,
    /// "removal waits: the workflow host refuses the package host's seat": the package stays installed until the owner fixes the
    /// seat (a retry, no force word).
    RemovalWaits,
    /// An uninstall of an owner that is not installed.
    NotInstalled,
    /// The store could not be read or written.
    Store(StoreFault),
    /// The table needs more pages than the bound allows; no sync was sent.
    TableTooLarge,
    /// The generation counter of the owner (or of the table) is used up.
    GenerationUsedUp,
}

/// A failed job: the cause, and the removal fault when files that should have gone stayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobFailure {
    /// Why the job failed.
    pub cause: Cause,
    /// The files of the package should have gone and the removal failed.
    pub files_stayed: Option<SystemFault>,
}

impl JobFailure {
    /// A failure that left no files behind that should have gone.
    #[must_use]
    pub const fn because(cause: Cause) -> Self {
        Self {
            cause,
            files_stayed: None,
        }
    }
}

impl From<StoreFault> for JobFailure {
    fn from(fault: StoreFault) -> Self {
        Self::because(Cause::Store(fault))
    }
}

/// A journal entry older than the stale bound: shown to the person, never deleted silently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaleWithdraw {
    /// The owner the withdraw names.
    pub owner: Owner,
    /// When it was journalled.
    pub journalled: SystemTime,
}
