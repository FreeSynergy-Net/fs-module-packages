//! Pattern: Graph walk + Specification – the closure of one offer: the offer and every offer it requires, transitively, as ONE set
//! that is installed in ONE transaction, and the gates asked about every member.
//!
//! Guarantees:
//! 1. Every name in `requires` is resolved through the caller's source, ONCE (a member that two offers require is one member).
//!    A name the source does not know refuses the whole closure (`requirement-not-offered`); so does an answer about another name.
//! 2. Cycles are LEGAL: `fs-starter`, `fs-module-person` and `fs-module-settings` require each other. A cycle is one strongly
//!    connected group; rpm and dnf install a set of local files that require each other in one transaction, so the cycle only
//!    forbids installing its members one by one, which this module never does.
//! 3. The members come in a STABLE dependency order: the groups in the order a group never requires a group after it, inside a group
//!    in the order the walk found them (the asked offer first, then its `requires` as the catalog lists them, breadth first). The
//!    same source gives the same order.
//! 4. Bounded: at most [`MAX_MEMBERS`] members (the steps of one install plan, [`fs_core_os::MAX_STEPS`]); one more refuses
//!    (`closure-too-large`) before the source is asked about it.
//! 5. [`Closure::judge`] asks the same gates about every member; one "no" refuses all (`requirement-gate-refused`, naming the member
//!    and its first gate; for the asked offer itself `gates-refused`). Only then are there [`Admitted`] values, one per member.

mod components;
mod refusal;
mod resolve;

pub use refusal::ClosureRefusal;
pub use resolve::{Closure, MAX_MEMBERS};
