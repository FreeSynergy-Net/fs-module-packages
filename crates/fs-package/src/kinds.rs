//! Pattern: Value object – which kinds of package (`fs:kind`) are installed and which are only announced.
//!
//! Data, not objects: today no kind is installed differently from another, so there is no behaviour to put behind a
//! trait. The composition root hands the two lists in; a kind that one day needs a way of its own gets it then.

use std::collections::BTreeSet;

/// The kinds of one module, by the text of `fs:kind`. A kind in neither list is not supported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kinds {
    installable: BTreeSet<String>,
    announced: BTreeSet<String>,
}

impl Kinds {
    /// From the two lists. A kind in both is installed: "announced" only speaks while it cannot be.
    #[must_use]
    pub fn new<'a>(
        installable: impl IntoIterator<Item = &'a str>,
        announced: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let own = |kind: &str| kind.to_owned();
        Self {
            installable: installable.into_iter().map(own).collect(),
            announced: announced.into_iter().map(own).collect(),
        }
    }

    /// Is this kind installed here?
    #[must_use]
    pub fn installable(&self, kind: &str) -> bool {
        self.installable.contains(kind)
    }

    /// Is this kind listed as "coming soon" and not installed yet?
    #[must_use]
    pub fn only_announced(&self, kind: &str) -> bool {
        self.announced.contains(kind) && !self.installable(kind)
    }
}
