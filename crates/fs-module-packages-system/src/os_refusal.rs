//! The no of an OS part, typed: ONE refusal type for the whole object.
//!
//! Pattern: Result Object - built by a constructor, never filled field by field. The OS crate is a leaf and does not know
//! `module::Refusal` (the edge form of the interfaces crate); the module edge maps the kind by its CODE ([`OsRefusalKind::code`]),
//! so no free text decides anything on the way out: the detail is for people only. "Not possible here" (the former
//! `Unsupported`, ADR 0045) is the kind [`OsRefusalKind::Unsupported`], not a second type.

use std::fmt;

/// Why an OS part said no. Closed on purpose: a new reason is a new variant, a new code and a new row at the module edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OsRefusalKind {
    /// The system or the person said no (a rule, a dialog, a policy): nothing was changed.
    Forbidden,
    /// Not possible on this family: the part is declared away or the system has no way (fail closed).
    Unsupported,
    /// The system could not be asked or its answer cannot be trusted: "unknown", never a guess.
    CannotProve,
    /// A run happened and did not do what was asked, or its result could not be shown (the package manager failed, the package did
    /// not arrive, a put-back is incomplete). The detail is for people.
    Failed,
    /// The offer was taken back (the person cancelled): nothing was changed.
    Cancelled,
    /// Nothing is there under the name asked for (a removal of a package that is not installed).
    NotFound,
    /// What was handed over is not what the command named (the file holds another package or version): it never reaches the system.
    NotAsked,
}

impl OsRefusalKind {
    /// The stable code the module edge maps (never free text).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Forbidden => "forbidden",
            Self::Unsupported => "unsupported",
            Self::CannotProve => "cannot-prove",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NotFound => "not-found",
            Self::NotAsked => "not-asked",
        }
    }
}

/// Pattern: Result Object - the refusal of an OS part with its kind, the capability it is about (if any) and a short text for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsRefusal {
    kind: OsRefusalKind,
    capability: Option<String>,
    detail: String,
}

impl OsRefusal {
    /// The system or the person said no, with `detail`.
    #[must_use]
    pub fn forbidden(detail: &str) -> Self {
        Self::of(OsRefusalKind::Forbidden, None, detail)
    }

    /// Not possible: `capability` (an id like `package.update`) has no way here, with the reason.
    #[must_use]
    pub fn unsupported(capability: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::of(
            OsRefusalKind::Unsupported,
            Some(capability.into()),
            &reason.into(),
        )
    }

    /// The system could not be asked or could not be proven, with `detail`.
    #[must_use]
    pub fn cannot_prove(detail: &str) -> Self {
        Self::of(OsRefusalKind::CannotProve, None, detail)
    }

    /// A run that failed or did not arrive, with `detail`.
    #[must_use]
    pub fn failed(detail: &str) -> Self {
        Self::of(OsRefusalKind::Failed, None, detail)
    }

    /// The offer was withdrawn: nothing was changed.
    #[must_use]
    pub fn cancelled() -> Self {
        Self::of(OsRefusalKind::Cancelled, None, "cancelled")
    }

    /// Nothing is installed under the name, with `detail`.
    #[must_use]
    pub fn not_found(detail: &str) -> Self {
        Self::of(OsRefusalKind::NotFound, None, detail)
    }

    /// What was handed over is not what was named, with `detail`.
    #[must_use]
    pub fn not_asked(detail: &str) -> Self {
        Self::of(OsRefusalKind::NotAsked, None, detail)
    }

    fn of(kind: OsRefusalKind, capability: Option<String>, detail: &str) -> Self {
        Self {
            kind,
            capability,
            detail: detail.to_owned(),
        }
    }

    /// The kind.
    #[must_use]
    pub fn kind(&self) -> OsRefusalKind {
        self.kind
    }

    /// The stable code of the kind.
    #[must_use]
    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    /// The capability it is about (`Unsupported`), when there is one.
    #[must_use]
    pub fn capability(&self) -> Option<&str> {
        self.capability.as_deref()
    }

    /// The text for people (never read by a machine).
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for OsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.capability {
            Some(capability) => write!(f, "{}: {capability} ({})", self.code(), self.detail),
            None => write!(f, "{}: {}", self.code(), self.detail),
        }
    }
}

impl std::error::Error for OsRefusal {}
