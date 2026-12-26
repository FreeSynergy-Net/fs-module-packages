//! What a row runs.
//!
//! Pattern: Strategy - [`Subject`] runs the processes of this crate by default; a mutant overrides one of them.
use super::world::World;
use crate::{
    DrainFailure, Drained, Installed, Installer, JobFailure, Journal, Owner, ParentCall, Ports,
    Reconcile, Reconciled, Uninstaller, Word, check_catalog,
};

/// What a row runs: the processes of this crate, unless a mutant overrides one. Shared by the threads of a row.
pub trait Subject: Sync {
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

    /// Install `owner` as a job over `ports` (a row that pauses the system install hands its own ports in).
    ///
    /// # Errors
    /// The job failed.
    fn job(
        &self,
        ports: Ports<'_>,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<Installed, JobFailure> {
        Installer::new(ports).install(owner, parent)
    }

    /// Drain the journal.
    ///
    /// # Errors
    /// The lock is busy, or the store failed.
    fn drain(&self, world: &World) -> Result<Drained, DrainFailure> {
        Journal::new(world.ports()).drain()
    }

    /// Reconcile as after a start (the whole sync, with no hello spacing).
    ///
    /// # Errors
    /// The store failed.
    fn reconcile(&self, world: &World) -> Result<Reconciled, JobFailure> {
        Reconcile::new(world.ports()).on_start()
    }

    /// Answer a hello of the workflow host over `ports`.
    ///
    /// # Errors
    /// The store failed.
    fn hello(&self, ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
        Reconcile::new(ports).on_hello()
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
