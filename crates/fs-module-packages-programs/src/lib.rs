//! The programs push of the package host: the contract with the workflow host and the order of one install and one removal.
//!
//! Pattern: Ports (`WorkflowHost`, `JobStore`, `SystemInstall`, `KeyMaker`, `Clock`, `HealthLine`) and Process Managers (`Installer`,
//! `Uninstaller`, `Journal`, `Reconcile`).
//!
//! One responsibility: a flow never outlives its program, also when the workflow host does not answer, and an old attempt never
//! undoes a newer one. The workflow host hears of a package only after the system install and the signature check, and only the
//! programs of the VERIFIED declaration; install STAGES a list and a commit after the installed record makes it active; every word
//! carries the owner (kind and package) and a generation per owner, stage and commit also the key of the job; a withdraw that could not be told is
//! journalled and replayed; a full `sync` (in pages) after every start and hello is the guarantee. A job holds the ONE lock across
//! the system install; a hello never waits for it (busy: the job sends the sync when it ends). No transport, no door client, no kernel crate:
//! the adapter on the door client signs and sends. The kit (feature `kit`) holds the test doubles, the rows and their mutants.
//! Written with AI help (Claude Sonnet 5.5, Claude Opus 5.5).
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod answer;
mod bounds;
mod call;
mod clock;
mod context;
mod failure;
mod generation;
mod health;
mod installer;
mod journal;
mod key;
mod lock;
mod owner;
mod page;
mod port;
mod ports;
mod reconcile;
mod store;
mod sync;
mod system;
mod uninstaller;
mod words;

#[cfg(feature = "kit")]
pub mod kit;

pub use answer::{Answer, Reason};
pub use bounds::{Bounds, BoundsData, BoundsRefusal, LEAST_CAPACITY};
pub use call::{MAX_PROGRAMS, ProgramsCall, ProgramsRefusal};
pub use clock::Clock;
pub use context::{Actor, CallContext, ParentCall, VerifiedCall};
pub use failure::{Cause, JobFailure, StaleWithdraw};
pub use generation::{Generation, TableGeneration};
pub use health::{Health, HealthBoard, HealthLine, LastSync, SyncOutcome, Withdraws};
pub use installer::{Installed, Installer};
pub use journal::{DrainFailure, Drained, Journal};
pub use key::{JobKey, JobKeyRefusal, KeyMaker};
pub use lock::{Busy, JobLock};
pub use owner::{Owner, PackageKind, PackageKindRefusal};
pub use page::{TooManyPages, page_line, page_text, pages};
pub use port::{Attempt, SyncEntry, SyncPage, SyncTable, WorkflowHost};
pub use ports::Ports;
pub use reconcile::{Notice, Reconcile, Reconciled, table};
pub use store::{Change, InstalledRecord, JobKind, JobRecord, JobStore, StoreFault, Withdraw};
pub use system::{SystemFault, SystemInstall};
pub use uninstaller::Uninstaller;
pub use words::{Word, check_catalog};
