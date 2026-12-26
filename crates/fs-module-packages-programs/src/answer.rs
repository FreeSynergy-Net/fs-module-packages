//! The answer of the workflow host to one of its words.
//!
//! Pattern: Value Object (a closed answer set). `Unreachable` is the ONLY answer that leaves the state there unknown: no answer within
//! the call bound, or a closed socket, nothing else. The adapter never turns it into `Accepted` or `Refused`, and a door refusal of
//! the stamp is a definite answer (`Refused(NotYourSeat)`), never `Unreachable`.

/// Why the workflow host refused a word. Nothing changed there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// The generation (or the table generation of a sync) is lower than the one the host holds: a newer job owns the package.
    Stale,
    /// A program of the call is owned by another package (the owner is the pair of kind and package); the whole call is refused.
    Owned,
    /// A commit with no matching staged list (generation and key).
    UnknownStage,
    /// Over a bound of the host (too many programs, a text too long).
    Bound,
    /// A parameter that does not parse.
    BadCall,
    /// The door refused the stamp, or the caller is not the package host's seat.
    NotYourSeat,
}

/// What came back for one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Done (or done before: the same key again changes nothing).
    Accepted,
    /// Definitely not done.
    Refused(Reason),
    /// No answer: the call may or may not have arrived.
    Unreachable,
}
