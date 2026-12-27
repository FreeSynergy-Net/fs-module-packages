//! The plan of ONE install, as the install helper reads it.
//!
//! Pattern: Value Object (parse, don't validate) behind a Verified-Input gate. The package service writes the plan, the door signs it, and
//! the helper (which runs with administrator rights and is handed ONLY a [`fs_core_os::PlanId`]) reads it back: the helper's
//! `PlanVerifier` hands over the exact bytes a trusted key signed ([`fs_core_door_signing::VerifiedPlan`]), and [`InstallPlan::from_verified`]
//! reads THOSE bytes, once, into a typed record. There is no argument list and no free text in the record: the helper builds the one root
//! command itself from compiled words, so a plan written by a service (possibly driven by an AI) can never add a flag.
//!
//! The file is TOML with closed keys and the key `format = "fs-install-plan/1"` first (the one reader `parse_toml` of the door checks it). The id of a
//! plan is NOT in the file: it is the content address of the file ([`fs_core_os::PlanId::of_plan`]), so the person who sees the id in the prompt approves exactly the bytes
//! that were signed:
//!
//! ```toml
//! format = "fs-install-plan/1"
//! package = "tasks"
//! version = "1.2.3"
//! system = "rpm"
//! digest = "<64 lowercase hex digits: the SHA-256 of the staged file>"
//! staged = "tasks-1.2.3.rpm"
//! ```
//!
//! The package's own signature is NOT in the plan: the door checks it when the file is staged, the plan carries the digest of exactly
//! those bytes, and the helper compares the digest of the file it opens with it before the package tool (which checks the package
//! signature itself, as root) is started. Every refusal is ONE equal answer outward ([`PlanRefused`]); the reason goes to the audit only.

mod draft;
mod plan;
mod refusal;
mod values;

pub use draft::{PLAN_MAX, PlanBytes, PlanDraft};
pub use plan::InstallPlan;
pub use refusal::{PlanRefusalReason, PlanRefused};
pub use values::{StagedDigest, StagedName};

#[cfg(test)]
mod test_plan;
