//! The switches and the per-owner lists of the modelled workflow host.
//!
//! Pattern: Test Double (model data) - the host-side mutants as a switch, and the staged and active list of one owner.
use crate::{Generation, JobKey};

/// A host-side mutant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostMutant {
    /// The host as agreed.
    #[default]
    None,
    /// MUTANT: the generation of a word is not compared with the one held.
    NoGenerationCompare,
    /// MUTANT: a sync only adds; a package not named stays.
    SyncOnlyAdds,
    /// MUTANT: the table generation of a sync is not compared.
    NoTableCompare,
    /// MUTANT: a sync is compared only with the syncs applied, not with the table generations seen from every word.
    CompareOnlyApplied,
}

/// The lists of one owner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// The highest generation applied (a tombstone after a removal).
    pub held: Generation,
    /// The staged list: generation, key, programs.
    pub staged: Option<(Generation, JobKey, Vec<String>)>,
    /// The active list: generation, programs.
    pub active: Option<(Generation, Vec<String>)>,
}
