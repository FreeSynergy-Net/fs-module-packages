//! Pattern: Strategy – one object per kind of package (`fs:kind`) this module can install.

use fs_kernel_catalogs::registry::Keyed;

/// Pattern: Strategy – what this module does with one kind of package; [`Keyed::key`] is the text of `fs:kind`.
///
/// Today the only question is "is there one". What installing a kind does comes with the install flow.
pub trait KindHandler: Keyed + Send + Sync {}

/// A kind that needs nothing of its own: it is installed like any other.
#[derive(Debug, Clone, Copy)]
pub struct ListedKind(&'static str);

impl ListedKind {
    /// The kind under this name.
    #[must_use]
    pub fn new(kind: &'static str) -> Self {
        Self(kind)
    }
}

impl Keyed for ListedKind {
    fn key(&self) -> &str {
        self.0
    }
}

impl KindHandler for ListedKind {}
