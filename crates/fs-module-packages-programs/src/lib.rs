//! The programs push of the package host. Pattern: Port (`WorkflowHost`) and a small Process Manager (`Push`: the ORDER of the calls).
//!
//! One responsibility: tell the workflow host which programs a package owns, and take them back. The names come from the VERIFIED
//! declaration of the package only (`Declared.programs`), never from a file of the package folder; the workflow host accepts a flow's
//! `for` only on the stamp of the package host and only for a program that is in the call. This crate knows the two words as a port
//! and owns the rules of the call (1 to 16 names, no duplicate, one text) and the order: install AFTER the system install and the
//! signature check, uninstall BEFORE the files go, and a refused uninstall keeps the package installed. No transport, no kernel crate.
//! Written with AI help (Claude Sonnet 5.5).
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod call;
mod port;
mod push;

pub use call::{MAX_PROGRAMS, ProgramsCall, ProgramsRefusal};
pub use port::{PushRefusal, WorkflowHost};
pub use push::Push;
