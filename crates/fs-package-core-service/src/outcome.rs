//! Pattern: Value object – what one install did (every member of the closure and the one plan) and why one did not happen (one code
//! word and a detail for people).

use fs_core_os::PlanId;
use fs_package::ClosureRefusal;

use crate::ports::PlaceRefused;

/// One member of an install: a package of the closure, as it was staged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledMember {
    /// The package.
    pub package: String,
    /// The version that was staged.
    pub version: String,
    /// The digest of the staged bytes, as the offer names it.
    pub digest: String,
}

/// What an install did: every member of the closure of the asked offer, in the order of the one plan, and the plan id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// Every member, in closure order (dependency first); the asked offer is one of them ([`Self::root`]).
    pub members: Vec<InstalledMember>,
    /// The place of the asked offer in [`Self::members`].
    pub root: usize,
    /// The id of the ONE install plan, when the install went by a plan (the helper installs every member in one transaction); `None`
    /// when the target placed the package (a closure of one member only).
    pub plan: Option<PlanId>,
}

impl Installed {
    /// The asked offer.
    ///
    /// # Panics
    /// Never: the installer makes `root` a place in `members`.
    #[must_use]
    pub fn root(&self) -> &InstalledMember {
        &self.members[self.root]
    }
}

/// Why an install did not happen: a code word for the answer and a detail for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The code word of the refusal (`not-offered`, `gates-refused`, ...).
    pub code: &'static str,
    /// The detail: the first reason of the gates, the refusal of the system; for a required member it starts with its name.
    pub detail: Option<String>,
}

impl Refused {
    pub(crate) fn new(code: &'static str) -> Self {
        Self { code, detail: None }
    }

    pub(crate) fn with(code: &'static str, detail: String) -> Self {
        Self {
            code,
            detail: Some(detail),
        }
    }
}

impl From<PlaceRefused> for Refused {
    fn from(refused: PlaceRefused) -> Self {
        Self::with(
            "place-refused",
            format!("{}: {}", refused.code, refused.detail),
        )
    }
}

impl From<ClosureRefusal> for Refused {
    fn from(refused: ClosureRefusal) -> Self {
        Self {
            code: refused.code(),
            detail: refused.detail(),
        }
    }
}
