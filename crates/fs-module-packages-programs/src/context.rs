//! Where a call to the workflow host comes from: the marker the adapter turns into a stamp.
//!
//! Pattern: Value Object (the origin rule as data). A call made inside a job of a person or an AI actor goes with a RUN stamp whose
//! parent is that job's call, so an install started by an AI actor stays marked AI at the workflow host and the package host cannot
//! launder an origin. Only the calls with no job behind them (a sync after a hello or a start, a replayed withdraw whose parent call
//! no longer exists) use the module's own seat stamp. The parent is built only from a call the door verified ([`VerifiedCall`]),
//! never from a free text; the trait is SEALED: it is implemented here for the door's `Verified` and for nothing else (the kit's fake,
//! only under the feature `kit`). No signing here: the adapter signs.

use fs_connection_local_contract::Acting;
use fs_door_client::Verified;

/// Who started the job a call belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Actor {
    /// A person.
    Person,
    /// An AI actor (its calls stay marked as such).
    AiActor,
}

/// The seal of [`VerifiedCall`]: a trait in a module nobody outside this crate can name, so nobody outside it can implement the trait.
mod sealed {
    pub trait Sealed {}
}

pub(crate) use sealed::Sealed;

/// A call the door has VERIFIED: the only source of a [`ParentCall`].
///
/// SEALED: it is implemented in this crate for the door's [`Verified`] and for nothing else, sealed except the kit fake, which only
/// dev-dependencies may enable (the kit's `VerifiedFake`, under the feature `kit`; a test guards that no normal dependency takes it). A crate that implements it over a free text does not compile:
///
/// ```compile_fail
/// use fs_module_packages_programs::{Actor, ParentCall, VerifiedCall};
/// struct Forged;
/// impl VerifiedCall for Forged {
///     fn call(&self) -> String { "any text".to_owned() }
///     fn actor(&self) -> Actor { Actor::Person }
/// }
/// let _ = ParentCall::of(&Forged);
/// ```
pub trait VerifiedCall: sealed::Sealed {
    /// The identity the door gave the call.
    fn call(&self) -> String;
    /// Who made it, as the door verified it.
    fn actor(&self) -> Actor;
}

impl Sealed for Verified {}

/// The door's own verified call. Its identity is the nonce of its stamp in hex (the door makes it fresh for every stamp). Its actor is
/// the KIND of the actor that started the chain (`origin_acting`, never the own acting of a run): a person is a person, and everything
/// else (an AI, a machine) stays marked as an AI actor, the stricter side, so a call can never become a person's by this mapping.
impl VerifiedCall for Verified {
    fn call(&self) -> String {
        use std::fmt::Write as _;
        self.stamp()
            .nonce()
            .iter()
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            })
    }

    fn actor(&self) -> Actor {
        match self.origin_acting() {
            Acting::Person => Actor::Person,
            _ => Actor::AiActor,
        }
    }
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
            call: verified.call(),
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
