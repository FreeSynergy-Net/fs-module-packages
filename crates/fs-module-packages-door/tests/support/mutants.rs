//! The subject of the rows and its mutants: one switch per broken rule, so each row can show that it turns red.
//!
//! Pattern: Test Double (mutant, as a switch) - every variant runs the REAL handler with one broken adapter in front of a port or of
//! the handler; everything it does not break is the real code.

use fs_connection_local::{Answer, Handler};
use fs_connection_local_contract::Acting;
use fs_connection_local_contract::names::ParticipantName;
use fs_core_command::{Command, decode, encode};
use fs_door_client::Verified;
use fs_module_packages_door::{HelloResync, ReadyHandler, Resync, Seat, WorkflowHostSeat};
use fs_module_packages_programs::Reconcile;

/// What is tested: a handler of the word over a seat name and a reconcile.
pub trait Subject: Sync {
    /// The handler the package host serves.
    fn handler<'a>(
        &self,
        seat: ParticipantName,
        reconcile: Reconcile<'a>,
    ) -> Box<dyn Handler<Verified> + 'a>;
}

/// The real handler with the real adapters.
pub struct Real;

impl Subject for Real {
    fn handler<'a>(
        &self,
        seat: ParticipantName,
        reconcile: Reconcile<'a>,
    ) -> Box<dyn Handler<Verified> + 'a> {
        Box::new(ReadyHandler::new(
            WorkflowHostSeat::named(seat),
            HelloResync::new(reconcile),
        ))
    }
}

/// One broken rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutant {
    /// The seat check lets every caller pass.
    AnySeat,
    /// The parameters are dropped before the handler reads the call (a call with parameters reads as the plain word).
    ParamsPass,
    /// The resync ignores the hello spacing (the start path, every call syncs).
    NoSpacing,
    /// The word is answered without a resync.
    NoResync,
    /// The seat check forgets that writes are stopped.
    IgnoreWritesStopped,
    /// The seat check forgets the acting (only the seat name and open writes count).
    IgnoreActing,
}

/// The seat that says yes to everyone.
struct Everyone;

impl Seat<Verified> for Everyone {
    fn is_workflow_host(&self, _call: &Verified) -> bool {
        true
    }
}

/// The seat check without the writes condition.
struct WritesForgotten(ParticipantName);

impl Seat<Verified> for WritesForgotten {
    fn is_workflow_host(&self, call: &Verified) -> bool {
        call.stamp().acting() == Acting::Machine && call.stamp().seat() == Some(&self.0)
    }
}

/// The seat check without the acting condition.
struct ActingForgotten(ParticipantName);

impl Seat<Verified> for ActingForgotten {
    fn is_workflow_host(&self, call: &Verified) -> bool {
        call.stamp().seat() == Some(&self.0) && call.write().is_ok()
    }
}

/// The resync without the spacing.
struct Unspaced<'a>(Reconcile<'a>);

impl Resync for Unspaced<'_> {
    fn resync(&self) {
        let _ = self.0.on_start();
    }
}

/// The resync that does nothing.
struct Nothing;

impl Resync for Nothing {
    fn resync(&self) {}
}

/// The real handler behind an adapter that strips the parameters of every call.
struct Stripped<H>(H);

impl<H: Handler<Verified>> Handler<Verified> for Stripped<H> {
    fn handle(&self, call: &Verified, body: &[u8]) -> Answer {
        let plain = decode(body)
            .ok()
            .and_then(|command| {
                Command::new(command.mode(), command.target().clone(), Vec::new()).ok()
            })
            .and_then(|command| encode(&command).ok());
        self.0.handle(call, &plain.unwrap_or_else(|| body.to_vec()))
    }
}

impl Subject for Mutant {
    fn handler<'a>(
        &self,
        seat: ParticipantName,
        reconcile: Reconcile<'a>,
    ) -> Box<dyn Handler<Verified> + 'a> {
        let real_seat = WorkflowHostSeat::named(seat.clone());
        match self {
            Self::AnySeat => Box::new(ReadyHandler::new(Everyone, HelloResync::new(reconcile))),
            Self::ParamsPass => Box::new(Stripped(ReadyHandler::new(
                real_seat,
                HelloResync::new(reconcile),
            ))),
            Self::NoSpacing => Box::new(ReadyHandler::new(real_seat, Unspaced(reconcile))),
            Self::NoResync => Box::new(ReadyHandler::new(real_seat, Nothing)),
            Self::IgnoreWritesStopped => Box::new(ReadyHandler::new(
                WritesForgotten(seat),
                HelloResync::new(reconcile),
            )),
            Self::IgnoreActing => Box::new(ReadyHandler::new(
                ActingForgotten(seat),
                HelloResync::new(reconcile),
            )),
        }
    }
}
