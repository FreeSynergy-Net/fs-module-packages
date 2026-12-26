//! The two counters of the package host's store: the generation of one package and the generation of the whole table.
//!
//! Pattern: Value Object (a monotonic counter: it is read from the store and raised only through [`Generation::raised`]; nothing
//! lowers it). The workflow host keeps the highest generation it applied and refuses a lower one, so an old attempt never undoes a
//! newer one.

/// The counter of one package: raised by every job that touches the package (install, update, uninstall), written in the same
/// store write as the job's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Generation(u64);

impl Generation {
    /// The generation of a package the store has never seen.
    pub const NONE: Self = Self(0);

    /// The generation as the store keeps it (the store adapter reads it back; only the store writes it).
    #[must_use]
    pub const fn stored(value: u64) -> Self {
        Self(value)
    }

    /// The next generation, or `None` when the counter is used up (a store that raised it 2^64 times; the job does not run).
    #[must_use]
    pub const fn raised(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }

    /// The number, for the wire and the store.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// The counter of the whole table of the package host: raised by every job and every sync. The workflow host refuses a sync lower
/// than the highest one it applied, so a late old sync cannot remove a newer install.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableGeneration(u64);

impl TableGeneration {
    /// The table generation of a store that has run no job and no sync.
    pub const NONE: Self = Self(0);

    /// The table generation as the store keeps it.
    #[must_use]
    pub const fn stored(value: u64) -> Self {
        Self(value)
    }

    /// The next table generation, or `None` when the counter is used up.
    #[must_use]
    pub const fn raised(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }

    /// The number, for the wire and the store.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}
