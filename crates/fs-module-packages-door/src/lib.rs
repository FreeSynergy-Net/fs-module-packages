//! The package host's side of the one word the workflow host calls: `packages.workflow-ready`, once after each of its hellos.
//!
//! Order of a call (fail closed, the first refusal ends it):
//! 1. the [`Seat`] judges the verified call: only the workflow host's exact seat, acting as a machine, with writes open, passes;
//!    everything else is `not-your-seat`. The seat name is data of the seat record, never a constant;
//! 2. the body is read as a typed command: an act on the word `workflow-ready` of the module `packages`, with NO parameters; anything
//!    else is `bad-call`;
//! 3. the [`Resync`] runs (the reconcile of the programs push; a call inside the hello spacing sends nothing) and the answer is `accepted`.
//!
//! Written with AI help (Claude Opus 5.5).
//!
//! Pattern: Chain of Responsibility over two ports (seat, resync); the handler holds no rights and no state of its own.
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod answer;
mod handler;
mod ports;
mod read;
mod resync;
mod seat;

pub use answer::{BAD_CALL, NOT_YOUR_SEAT};
pub use handler::ReadyHandler;
pub use ports::{Resync, Seat};
pub use read::{MODULE, WORD};
pub use resync::HelloResync;
pub use seat::WorkflowHostSeat;
