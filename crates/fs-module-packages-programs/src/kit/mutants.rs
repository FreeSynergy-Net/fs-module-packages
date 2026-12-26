//! The mutants of the rows: one switch per broken rule, so a row can show that it turns red.
//!
//! Pattern: Test Double (mutant, as a switch) - every variant runs the real process with a broken adapter in front of a port, or a
//! short broken path of [`mutant_paths`](super::mutant_paths); everything it does not break is the real process.
use std::sync::atomic::AtomicU32;

use super::mutant_health::{self, Record};
use super::mutant_hello;
use super::mutant_paths::{self, Break, Knob};
use super::mutant_ports::{self, HostSwitch, KeepingSystem, MutantHost};
use super::subject::Subject;
use super::system::FolderSystem;
use super::world::World;
use crate::{
    DrainFailure, Drained, Installed, Installer, JobFailure, Owner, ParentCall, Ports, Reconciled,
    Uninstaller, Word,
};

/// One broken rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutant {
    /// The programs come from the package folder, not the verified declaration.
    FromFolder,
    /// The commit goes before the installed record is written.
    CommitBeforeRecord,
    /// A removal keeps the files (the package stays installed).
    KeepFiles,
    /// A retry sends a new key.
    NewKeyOnRetry,
    /// The undo word is never sent.
    NoUndo,
    /// An unanswered stage is taken as accepted (and committed).
    TrustUnreachable,
    /// A replayed withdraw carries the generation the store holds now.
    ReplayCurrentGeneration,
    /// The lower withdraws are superseded in a write of their own.
    SupersedeApart,
    /// An uninstall removes the files before the word.
    FilesFirst,
    /// An uninstall of a package without programs sends the word anyway.
    WordWithoutPrograms,
    /// The catalog check knows only three of the four words.
    ThreeWords,
    /// A call inside a job goes with the module's seat stamp.
    SeatStampInJob,
    /// A door refusal of the seat is taken as `Unreachable`.
    SeatAsUnreachable,
    /// A sync runs without the lock of jobs and syncs.
    SyncWithoutLock,
    /// An install does not drain the journal first.
    NoDrainFirst,
    /// A sync goes on with the next page after a page failed.
    PagesAfterFailure,
    /// A page takes any number of packages (only the bytes bound).
    NoPackageBound,
    /// A table over the capacity is cut to it and sent (the workflow host would remove the rest).
    CutTable,
    /// A hello waits for the lock of a running job.
    HelloWaits,
    /// A hello that finds the lock busy leaves no flag: the sync after the job is lost.
    FlagLost,
    /// The hello spacing is checked and set in two steps.
    SpacingApart,
    /// A clock that went back is read as inside the spacing: hellos are blocked until the clock passes the old slot.
    BackwardsBlocks,
    /// The sync a job sends after a busy hello drops its outcome (the health board never hears of it).
    DropDeferredOutcome,
    /// The health board keeps the first sync and ignores every later one.
    KeepFirst,
    /// A sync that failed on the store is shown as accepted.
    FaultAsAccepted,
    /// A used-up table generation is shown as a fault of the store.
    UsedUpAsFault,
}

impl Mutant {
    fn host_switch(self) -> Option<HostSwitch> {
        match self {
            Self::NewKeyOnRetry => Some(HostSwitch::Rekey),
            Self::NoUndo => Some(HostSwitch::NoUndo),
            Self::TrustUnreachable => Some(HostSwitch::TrustUnreachable),
            Self::SeatAsUnreachable => Some(HostSwitch::SeatAsUnreachable),
            _ => None,
        }
    }

    /// Run `work` with the ports of `world`, broken as this mutant breaks them.
    fn with_ports<T>(self, world: &World, work: &dyn Fn(Ports<'_>) -> T) -> T {
        let host = self.host_switch().map(|switch| MutantHost {
            inner: &world.host,
            switch,
            keys: &world.keys,
            stages: AtomicU32::new(0),
        });
        let folder = FolderSystem(&world.system);
        let keeping = KeepingSystem(&world.system);
        let mut ports = world.ports();
        if let Some(host) = &host {
            ports.host = host;
        }
        match self {
            Self::FromFolder => ports.system = &folder,
            Self::KeepFiles => ports.system = &keeping,
            _ => {}
        }
        work(ports)
    }
}

impl Subject for Mutant {
    fn install(
        &self,
        world: &World,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<Installed, JobFailure> {
        let knob = match self {
            Self::CommitBeforeRecord => Knob::CommitFirst,
            Self::SupersedeApart => Knob::SupersedeApart,
            Self::SeatStampInJob => Knob::SeatStamp,
            Self::NoDrainFirst => Knob::NoDrain,
            _ => {
                return self.with_ports(world, &|ports| {
                    Installer::new(ports).install(owner, parent.clone())
                });
            }
        };
        mutant_paths::install(world, owner, parent, knob)
    }

    fn uninstall(
        &self,
        world: &World,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<(), JobFailure> {
        match self {
            Self::FilesFirst => mutant_paths::uninstall_files_first(world, owner, parent),
            Self::WordWithoutPrograms => mutant_ports::word_without_programs(world, owner, parent),
            _ => self.with_ports(world, &|ports| {
                Uninstaller::new(ports).uninstall(owner, parent.clone())
            }),
        }
    }

    fn drain(&self, world: &World) -> Result<Drained, DrainFailure> {
        if *self == Self::ReplayCurrentGeneration {
            return mutant_paths::drain_current(world).map_err(DrainFailure::from);
        }
        crate::Journal::new(world.ports()).drain()
    }

    fn reconcile(&self, world: &World) -> Result<Reconciled, JobFailure> {
        match self {
            Self::SyncWithoutLock => mutant_paths::reconcile(world, Break::Unlocked),
            Self::PagesAfterFailure => mutant_paths::reconcile(world, Break::GoOn),
            Self::NoPackageBound => mutant_paths::reconcile(world, Break::Unbounded),
            Self::CutTable => mutant_paths::reconcile(world, Break::Truncate),
            Self::KeepFirst => mutant_health::reconcile(world.ports(), Record::KeepFirst),
            Self::FaultAsAccepted => {
                mutant_health::reconcile(world.ports(), Record::FaultAsAccepted)
            }
            Self::UsedUpAsFault => mutant_health::reconcile(world.ports(), Record::UsedUpAsFault),
            _ => crate::Reconcile::new(world.ports()).on_start(),
        }
    }

    fn job(
        &self,
        ports: Ports<'_>,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<Installed, JobFailure> {
        if *self == Self::DropDeferredOutcome {
            return mutant_health::job_dropping_outcome(ports, owner, parent);
        }
        Installer::new(ports).install(owner, parent)
    }

    fn hello(&self, ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
        match self {
            Self::HelloWaits => mutant_hello::waits(ports),
            Self::FlagLost => mutant_hello::flag_lost(ports),
            Self::SpacingApart => mutant_hello::spacing_apart(ports),
            Self::BackwardsBlocks => mutant_hello::back_blocks(ports),
            _ => crate::Reconcile::new(ports).on_hello(),
        }
    }

    fn catalog(&self, names: &[&str]) -> Result<(), Word> {
        if *self != Self::ThreeWords {
            return crate::check_catalog(names);
        }
        match Word::ALL[..3]
            .iter()
            .find(|word| !names.contains(&word.name()))
        {
            Some(missing) => Err(*missing),
            None => Ok(()),
        }
    }
}
