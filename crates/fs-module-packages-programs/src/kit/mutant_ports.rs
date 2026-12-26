//! Broken adapters in front of the pretended ports: each one does what the contract forbids an adapter to do.
//!
//! Pattern: Decorator (a switch in front of a real fake), used only by the mutants.
use std::sync::atomic::{AtomicU32, Ordering};

use super::host::FakeWorkflowHost;
use super::system::FakeSystem;
use super::world::World;
use crate::{
    Answer, Attempt, CallContext, Generation, JobFailure, JobKey, KeyMaker, Owner, ParentCall,
    ProgramsCall, Reason, SyncPage, SystemFault, SystemInstall, TableGeneration, Uninstaller,
    WorkflowHost,
};

/// What the broken host adapter does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostSwitch {
    /// Every retry of a stage sends a new key.
    Rekey,
    /// The undo word is never sent: an uninstall inside a job is `Unreachable` at once.
    NoUndo,
    /// An unanswered stage is taken as `Accepted`.
    TrustUnreachable,
    /// A door refusal of the seat is taken as `Unreachable`.
    SeatAsUnreachable,
}

/// The broken host adapter.
pub struct MutantHost<'a> {
    /// The host behind it.
    pub inner: &'a FakeWorkflowHost,
    /// What is broken.
    pub switch: HostSwitch,
    /// The source of the new keys of [`HostSwitch::Rekey`].
    pub keys: &'a dyn KeyMaker,
    /// The stages sent so far.
    pub stages: AtomicU32,
}

impl MutantHost<'_> {
    fn seat(&self, answer: Answer) -> Answer {
        if self.switch == HostSwitch::SeatAsUnreachable
            && answer == Answer::Refused(Reason::NotYourSeat)
        {
            return Answer::Unreachable;
        }
        answer
    }
}

impl WorkflowHost for MutantHost<'_> {
    fn stage(
        &self,
        context: &CallContext,
        programs: &ProgramsCall,
        mut attempt: Attempt,
    ) -> Answer {
        if self.stages.fetch_add(1, Ordering::SeqCst) > 0 && self.switch == HostSwitch::Rekey {
            attempt.key = JobKey::from_bytes(self.keys.fresh());
        }
        let answer = self.inner.stage(context, programs, attempt);
        if self.switch == HostSwitch::TrustUnreachable && answer == Answer::Unreachable {
            return Answer::Accepted;
        }
        self.seat(answer)
    }

    fn commit(&self, context: &CallContext, owner: &Owner, attempt: Attempt) -> Answer {
        self.seat(self.inner.commit(context, owner, attempt))
    }

    fn uninstall(
        &self,
        context: &CallContext,
        owner: &Owner,
        generation: Generation,
        table: TableGeneration,
    ) -> Answer {
        if self.switch == HostSwitch::NoUndo && matches!(context, CallContext::InsideJob { .. }) {
            return Answer::Unreachable;
        }
        self.seat(self.inner.uninstall(context, owner, generation, table))
    }

    fn sync(&self, context: &CallContext, page: &SyncPage) -> Answer {
        self.seat(self.inner.sync(context, page))
    }
}

/// The broken system adapter: a removal that says it removed and keeps the files.
pub struct KeepingSystem<'a>(pub &'a FakeSystem);

impl SystemInstall for KeepingSystem<'_> {
    fn install(&self, owner: &Owner) -> Result<Option<ProgramsCall>, SystemFault> {
        self.0.install(owner)
    }

    fn remove(&self, _owner: &Owner) -> Result<(), SystemFault> {
        Ok(())
    }
}

/// The broken uninstall of a package without programs: the word goes anyway, then the real uninstall.
///
/// # Errors
/// The job failed.
pub fn word_without_programs(
    world: &World,
    owner: &Owner,
    parent: ParentCall,
) -> Result<(), JobFailure> {
    let generation = world
        .store
        .held()
        .generations
        .get(&owner.to_string())
        .copied()
        .unwrap_or_default();
    let context = CallContext::InsideJob {
        parent: parent.clone(),
    };
    let _ = WorkflowHost::uninstall(
        &world.host,
        &context,
        owner,
        generation,
        TableGeneration::NONE,
    );
    Uninstaller::new(world.ports()).uninstall(owner, parent)
}
