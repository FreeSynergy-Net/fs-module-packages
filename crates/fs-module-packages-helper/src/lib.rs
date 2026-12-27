//! The install helper: what runs with administrator rights after ONE prompt.
//!
//! Pattern: Pipeline of fail-closed steps behind ports (Hexagonal) - the helper is started by `pkexec` with ONE argument, the plan id (32
//! lowercase hex digits; the privilege part of the OS builds exactly that line and nothing else). It then: reads the signed plan and its
//! detached signature from the private place of the person who asked ([`PlanStore`]), has the pinned keys of the installation verify them
//! ([`PlanVerifier`]), reads the verified bytes ONCE into the typed [`InstallPlan`], reads the staged file once by the name the plan gives,
//! makes a [`Staged`] of it (the digest is computed here and must be the plan's digest) and hands the order to the package system
//! ([`Installer`]). Nothing the helper does is steered by anything but the plan id and the signed plan: no argument list, no environment,
//! no free text.
//!
//! EVERY refusal is one answer outward ([`Outcome::Refused`], the same words and the same exit code for all); the reason goes to the
//! audit port only, so a caller learns nothing about what was wrong.

#![cfg(target_os = "linux")]

mod audit;
mod flow;
mod host;
#[cfg(feature = "rpm")]
mod installer;
mod person;
mod polkit;
mod ports;
#[cfg(feature = "rpm")]
mod real;
mod root;
mod store;

pub use audit::LogFile;
pub use flow::{HelperRefusal, Outcome, run};
pub use host::{UID_MIN, person_gid, person_of};
#[cfg(feature = "rpm")]
pub use installer::RpmInstaller;
pub use person::as_person;
pub use polkit::{ACTION_ID, EXEC_PATH, POLICY, PolicyProblem, check_installed};
pub use ports::{Audit, Installer, PlanFiles, PlanStore, StoreRefused};
#[cfg(feature = "rpm")]
pub use real::run_process;
pub use root::DirectRoot;
pub use store::PersonStore;

#[cfg(test)]
mod test_flow;
#[cfg(test)]
mod test_tail;
