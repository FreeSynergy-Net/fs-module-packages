//! What a row runs.
//!
//! Pattern: Strategy - [`Subject`] runs the processes of this crate by default; a mutant overrides one of them.
use super::world::World;
use crate::{
    Drained, Installed, Installer, JobFailure, Journal, Owner, ParentCall, Reconcile, Reconciled,
    StoreFault, Uninstaller, Word, check_catalog,
};

/// What a row runs: the processes of this crate, unless a mutant overrides one.
pub trait Subject {
    /// Install `owner`.
    ///
    /// # Errors
    /// The job failed.
    fn install(
        &self,
        world: &World,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<Installed, JobFailure> {
        Installer::new(world.ports()).install(owner, parent)
    }

    /// Remove `owner`.
    ///
    /// # Errors
    /// The job failed.
    fn uninstall(
        &self,
        world: &World,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<(), JobFailure> {
        Uninstaller::new(world.ports()).uninstall(owner, parent)
    }

    /// Drain the journal.
    ///
    /// # Errors
    /// The store failed.
    fn drain(&self, world: &World) -> Result<Drained, StoreFault> {
        Journal::new(world.ports()).drain()
    }

    /// Reconcile after a hello (a fresh reconcile: no hello came before).
    ///
    /// # Errors
    /// The store failed.
    fn reconcile(&self, world: &World) -> Result<Reconciled, JobFailure> {
        Reconcile::new(world.ports()).on_hello()
    }

    /// The adapter may start with the command names of the installed host.
    ///
    /// # Errors
    /// A missing word.
    fn catalog(&self, names: &[&str]) -> Result<(), Word> {
        check_catalog(names)
    }
}

/// The processes of this crate, as they are.
pub struct Real;

impl Subject for Real {}
