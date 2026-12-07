//! Pattern: Strategy in a Registry – one [`Gate`] object per reason to refuse an offer of the software catalog.
//! Deviation: not a Chain of Responsibility; no gate stops the others, a fold ([`Gates::judge`]) asks all of them.
//!
//! The one responsibility of this crate (module `packages`): what is installed here and what may be installed.
//! This first part answers "may it be installed". Deliberately NOT here: checking bytes, trust of the catalog file,
//! downgrade (a rule of the update plan), release channels, texts, package formats, rights.
//!
//! # The chain from a catalog entry to the system
//!
//! Only the first link exists in this crate today; the others are the duties of the install flow that comes next.
//! Each link takes what the one before it made, so none can be left out.
//!
//! 1. [`Gates::judge`] makes an [`Admitted`]: package, version and the one file chosen for this machine. Nothing
//!    else makes one. It says "a check is possible", NOT "the file is good". It cannot be copied and borrows the offer.
//! 2. Download takes the [`Admitted`] by value (never an address from elsewhere): the file from a mirror of
//!    [`Admitted::artifact`] that is offered (live), bounded by the size the catalog names, and the detached
//!    signature the same artifact names, into a private place.
//! 3. The `Verifier` (`fs-kernel-signing`) registered under the artifact's signature kind (the same registry the
//!    gate `unsigned` was built with) measures the file against [`Admitted::digest`] and then checks the signature.
//!    Its `Verified` is the only proof.
//! 4. `Staged::new(verified, bytes)` with exactly the bytes that were checked goes into the module's `Stage`.
//! 5. The command (`package.install`, `package.update`) names record = package, `version`, `digest`, `source`.
//!    It carries no bytes and no proof; the OS object takes both from the stage and measures the bytes again.

mod admitted;
mod gate;
mod gates;
mod kinds;
mod refusal;
pub mod rules;
mod ruling;

pub use admitted::Admitted;
pub use gate::{Candidate, Gate, Machine, Subject};
pub use gates::{FOLD, Gates};
pub use kinds::Kinds;
pub use refusal::{Refusal, Refusals};
pub use ruling::{Reason, Ruling};
