//! The word names the adapter needs from the catalog of the INSTALLED workflow host.
//!
//! Pattern: Specification (a closed check over the names the adapter read). The adapter reads the command names from the catalog of
//! the installed workflow host through the trusted path, never from a checkout, and hands them here; when one of the four is missing
//! (or the file could not be read, which is an empty list), the adapter does not start.

/// One word of the workflow host for the package host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// Stage a list.
    Install,
    /// Make the staged list active.
    Commit,
    /// Remove the lists of an owner.
    Uninstall,
    /// Replace the whole table.
    Sync,
}

impl Word {
    /// Every word the adapter sends.
    pub const ALL: [Self; 4] = [Self::Install, Self::Commit, Self::Uninstall, Self::Sync];

    /// The command name in the catalog of the workflow host.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Install => "workflow.install",
            Self::Commit => "workflow.commit",
            Self::Uninstall => "workflow.uninstall",
            Self::Sync => "workflow.sync",
        }
    }
}

/// The adapter may start: every word of [`Word::ALL`] is among `catalog` (the command names of the installed host).
///
/// # Errors
/// The first word that is missing; the adapter does not start.
pub fn check_catalog(catalog: &[&str]) -> Result<(), Word> {
    match Word::ALL
        .into_iter()
        .find(|word| !catalog.contains(&word.name()))
    {
        Some(missing) => Err(missing),
        None => Ok(()),
    }
}
