//! Pattern: Adapter – the door's verified call as the [`Seat`] of `workflow-ready`: exactly the workflow host's seat, nothing else.

use fs_connection_local_contract::Acting;
use fs_connection_local_contract::names::ParticipantName;
use fs_door_client::Verified;

use crate::Seat;

/// The seat the word accepts. The name is data of the package host (the seat record of the workflow host), never a constant and
/// never read from a message. The call has no job behind it, so it must act as a MACHINE: a person, an AI actor, a run and any other
/// module's seat are refused, and so is a call while writes are stopped (the word starts a sync, which is a write).
#[derive(Clone, Debug)]
pub struct WorkflowHostSeat {
    seat: ParticipantName,
}

impl WorkflowHostSeat {
    /// The seat of the workflow host, as its seat record names it.
    #[must_use]
    pub const fn named(seat: ParticipantName) -> Self {
        Self { seat }
    }
}

impl Seat<Verified> for WorkflowHostSeat {
    fn is_workflow_host(&self, call: &Verified) -> bool {
        let stamp = call.stamp();
        stamp.acting() == Acting::Machine
            && stamp.seat() == Some(&self.seat)
            && call.write().is_ok()
    }
}
