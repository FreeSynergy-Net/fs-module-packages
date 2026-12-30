//! Pattern: Value object – why a closure is not installed, as one named code and a detail for people. Closed: every code is listed.

use crate::Reason;
use crate::view::Name;

/// Why the closure of an offer cannot be installed. Each refuses the WHOLE install: no member is installed alone.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClosureRefusal {
    /// An offer requires an offer the source does not know (or the source answered another name).
    NotOffered {
        /// The offer that requires it.
        required_by: Name,
        /// The required offer that is missing.
        missing: Name,
    },
    /// The closure has more members than one plan has steps ([`super::MAX_MEMBERS`]).
    TooLarge,
    /// The gates refused one member.
    GateRefused {
        /// The member.
        member: Name,
        /// True when the member is the offer that was asked for (not a requirement of it).
        root: bool,
        /// The key of the first gate that said no.
        gate: String,
        /// Its reason.
        reason: Reason,
    },
}

impl ClosureRefusal {
    /// The code word: `requirement-not-offered`, `closure-too-large`, `requirement-gate-refused`, and for the asked offer itself the
    /// code of a single install, `gates-refused`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotOffered { .. } => "requirement-not-offered",
            Self::TooLarge => "closure-too-large",
            Self::GateRefused { root: true, .. } => "gates-refused",
            Self::GateRefused { root: false, .. } => "requirement-gate-refused",
        }
    }

    /// The detail for people: `<offer> requires <missing>`, `<gate>: <reason>` for the asked offer, `<member>: <gate>: <reason>` for a
    /// requirement; none for a closure that is too large.
    #[must_use]
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::NotOffered {
                required_by,
                missing,
            } => Some(format!(
                "{} requires {}",
                required_by.as_str(),
                missing.as_str()
            )),
            Self::TooLarge => None,
            Self::GateRefused {
                root: true,
                gate,
                reason,
                ..
            } => Some(format!("{gate}: {}", reason.code())),
            Self::GateRefused {
                member,
                gate,
                reason,
                ..
            } => Some(format!("{}: {gate}: {}", member.as_str(), reason.code())),
        }
    }
}
