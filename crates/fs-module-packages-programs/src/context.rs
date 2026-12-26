//! Where a call to the workflow host comes from: the marker the adapter turns into a stamp.
//!
//! Pattern: Value Object (the origin rule as data). A call made inside a job of a person or an AI actor goes with a RUN stamp whose
//! parent is that job's call, so an install started by an AI actor stays marked AI at the workflow host and the package host cannot
//! launder an origin. Only the calls with no job behind them (a sync after a hello or a start, a replayed withdraw whose parent call
//! no longer exists) use the module's own seat stamp. The parent is built only from a call the door verified ([`VerifiedCall`]),
//! never from a free text. No door code here: the adapter signs.

/// Who started the job a call belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Actor {
    /// A person.
    Person,
    /// An AI actor (its calls stay marked as such).
    AiActor,
}

/// A call the door has VERIFIED: the only source of a [`ParentCall`].
///
/// The adapter implements it for the door's verified call (and for nothing else); the kit offers a fake. There is no other way to
/// build a parent: no constructor takes a free text.
pub trait VerifiedCall {
    /// The identity the door gave the call.
    fn call(&self) -> &str;
    /// Who made it, as the door verified it.
    fn actor(&self) -> Actor;
}

/// The call of the job that the push belongs to: the parent of the run stamp. Built only from a [`VerifiedCall`]:
///
/// ```compile_fail
/// use fs_module_packages_programs::{Actor, ParentCall};
/// let forged = ParentCall { call: "any text".to_owned(), actor: Actor::Person };
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentCall {
    call: String,
    actor: Actor,
}

impl ParentCall {
    /// The parent of the job whose call the door verified as `verified`.
    #[must_use]
    pub fn of(verified: &impl VerifiedCall) -> Self {
        Self {
            call: verified.call().to_owned(),
            actor: verified.actor(),
        }
    }

    /// The identity the door gave the job's call (opaque here).
    #[must_use]
    pub fn call(&self) -> &str {
        &self.call
    }

    /// Who made it.
    #[must_use]
    pub const fn actor(&self) -> Actor {
        self.actor
    }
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
