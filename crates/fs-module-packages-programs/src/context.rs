//! Where a call to the workflow host comes from: the marker the adapter turns into a stamp.
//!
//! Pattern: Value Object (the origin rule as data). A call made inside a job of a person or an AI actor goes with a RUN stamp whose
//! parent is that job's call, so an install started by an AI actor stays marked AI at the workflow host and the package host cannot
//! launder an origin. Only the calls with no job behind them (a sync after a hello or a start, a replayed withdraw whose parent call
//! no longer exists) use the module's own seat stamp. No door code here: the adapter signs.

/// Who started the job a call belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Actor {
    /// A person.
    Person,
    /// An AI actor (its calls stay marked as such).
    AiActor,
}

/// The call of the job that the push belongs to: the parent of the run stamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentCall {
    /// The identity the door gave the job's call (opaque here).
    pub call: String,
    /// Who made it.
    pub actor: Actor,
}

/// The origin of one call to the workflow host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallContext {
    /// Inside a job: a run stamp with the job's call as parent.
    InsideJob {
        /// The job's call.
        parent: ParentCall,
    },
    /// No job behind the call: the module's own seat stamp.
    ModuleSeat,
}
