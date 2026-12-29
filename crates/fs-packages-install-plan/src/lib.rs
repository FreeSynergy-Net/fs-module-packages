//! The writer of the install plan: the package service's one step from typed values to the bytes the door signs.
//!
//! Pattern: Builder with a self-check. The ONE format, the ONE reader and every type of the plan live in `fs-core-os`
//! ([`fs_core_os::InstallPlan`], format word `fs-install-plan/2`); this crate owns none of them. It takes an [`InstallPlan`], renders its
//! canonical bytes, reads them back through [`InstallPlan::parse`] (a plan the helper would refuse is never written) and names the
//! [`PlanId`] of those bytes. The caller signs EXACTLY [`PlanBytes::bytes`] and names [`PlanBytes::id`] to the prompt; the bytes are never
//! edited or re-rendered after the id is named.

mod writer;

pub use writer::{PlanBytes, render};

#[cfg(test)]
mod tests;
