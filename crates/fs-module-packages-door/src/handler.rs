//! Pattern: Template Method (the order is fixed here; the seat and the resync are plugged in).

use fs_connection_local::{Answer, Handler};
use fs_core_command::decode;

use crate::answer::{BAD_CALL, NOT_YOUR_SEAT, accepted, refused};
use crate::read::is_ready;
use crate::{Resync, Seat};

/// The handler of `packages.workflow-ready`.
pub struct ReadyHandler<S, R> {
    seat: S,
    resync: R,
}

impl<S, R> ReadyHandler<S, R> {
    /// A handler over its two ports.
    #[must_use]
    pub const fn new(seat: S, resync: R) -> Self {
        Self { seat, resync }
    }

    /// The resync port (the service reads the outcome of the last resync through it).
    #[must_use]
    pub const fn resync(&self) -> &R {
        &self.resync
    }
}

impl<V, S: Seat<V>, R: Resync> Handler<V> for ReadyHandler<S, R> {
    fn handle(&self, call: &V, body: &[u8]) -> Answer {
        if !self.seat.is_workflow_host(call) {
            return refused(NOT_YOUR_SEAT);
        }
        if !decode(body).is_ok_and(|command| is_ready(&command)) {
            return refused(BAD_CALL);
        }
        self.resync.resync();
        accepted()
    }
}
