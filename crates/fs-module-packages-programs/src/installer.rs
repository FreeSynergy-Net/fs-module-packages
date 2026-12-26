//! One install of a package, with the push of its programs and every way back.
//!
//! Pattern: Process Manager. The order: (1) under the ONE lock, drain the journal, then raise the generation, make the key and
//! write the job record (superseding every pending withdraw of the owner below the new generation, in the same write); (2) the
//! system install and the signature check, which give the programs of the VERIFIED declaration (a package with none makes no call);
//! (3) stage; `Accepted`: write the installed record, then commit. A refusal rolls the install back with nothing journalled. An
//! `Unreachable` answer is asked again (the SAME call) inside the time box; then the install is undone with an uninstall of the same
//! generation, and when that is not answered either one withdraw is journalled - in the same write that deletes a record
//! already written, BEFORE the files go - and the files go anyway: a package never stays installed because another service is down.
//!
//! The job holds the ONE lock from its first write to its end, ACROSS the system install, which can wait minutes for a password.
//! The lock is not narrowed: a sync between the system install and the installed record would race with the job. A hello or a
//! drain that comes meanwhile does not wait (it is answered busy), and the job sends the sync a hello asked when it releases the
//! lock.
use crate::journal::{Drained, Journal};
use crate::ports::{Ports, attempt_of};
use crate::sync::release;
use crate::{
    Answer, CallContext, Cause, Change, Generation, InstalledRecord, JobFailure, JobKind,
    JobRecord, Owner, ParentCall, Reason, Withdraw,
};

/// A finished install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The generation the install holds.
    pub generation: Generation,
    /// What the drain before the install did (its stale entries are shown to the person).
    pub journal: Drained,
}

/// The installer of one package host.
pub struct Installer<'a> {
    ports: Ports<'a>,
}

impl<'a> Installer<'a> {
    /// The installer behind `ports`.
    #[must_use]
    pub const fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// Install `owner` for the job whose call is `parent`.
    ///
    /// # Errors
    /// [`JobFailure`]: its cause says what the job left behind.
    pub fn install(&self, owner: &Owner, parent: ParentCall) -> Result<Installed, JobFailure> {
        let held = self.ports.store.lock().hold();
        let done = self.install_held(owner, parent);
        release(self.ports, held);
        done
    }

    /// [`Installer::install`] inside the lock the caller holds (the caller releases it).
    pub(crate) fn install_held(
        &self,
        owner: &Owner,
        parent: ParentCall,
    ) -> Result<Installed, JobFailure> {
        let store = self.ports.store;
        let journal = Journal::new(self.ports).drain_held()?;
        let (record, mut changes) = self.ports.begin(owner, JobKind::Install)?;
        changes.push(Change::SupersedeWithdraws(owner.clone(), record.generation));
        store.write(&changes)?;
        let programs = match self.ports.system.install(owner) {
            Ok(programs) => programs,
            Err(fault) => {
                store.write(&[Change::DeleteJob(owner.clone())])?;
                return Err(JobFailure::because(Cause::System(fault)));
            }
        };
        let done = Installed {
            generation: record.generation,
            journal,
        };
        let installed = Change::PutInstalled(InstalledRecord {
            owner: owner.clone(),
            generation: record.generation,
            programs: programs.clone(),
        });
        let Some(call) = programs else {
            store.write(&[installed, Change::DeleteJob(owner.clone())])?;
            return Ok(done);
        };
        let context = CallContext::InsideJob { parent };
        let attempt = attempt_of(&record);
        let host = self.ports.host;
        match self
            .ports
            .ask(record.started, &|| host.stage(&context, &call, attempt))
        {
            Answer::Accepted => {}
            Answer::Refused(reason) => {
                return Err(self.roll_back(&record, false, Cause::Refused(reason)));
            }
            Answer::Unreachable => return Err(self.undo(&record, &context, false)),
        }
        store.write(&[installed])?;
        match self
            .ports
            .ask(record.started, &|| host.commit(&context, owner, attempt))
        {
            Answer::Accepted => {
                store.write(&[Change::DeleteJob(owner.clone())])?;
                Ok(done)
            }
            Answer::Refused(reason) => Err(self.roll_back(&record, true, Cause::Refused(reason))),
            Answer::Unreachable => Err(self.undo(&record, &context, true)),
        }
    }

    /// The workflow host gave no answer within the time box: take the programs back with an uninstall of the same attempt.
    fn undo(&self, record: &JobRecord, context: &CallContext, written: bool) -> JobFailure {
        let answer = self.ports.host.uninstall(
            context,
            &record.owner,
            record.generation,
            record.table_generation,
        );
        if matches!(answer, Answer::Accepted | Answer::Refused(Reason::Stale)) {
            return self.roll_back(record, written, Cause::Unreachable);
        }
        let mut changes = vec![
            Change::AddWithdraw(Withdraw {
                owner: record.owner.clone(),
                generation: record.generation,
                journalled: self.ports.clock.now(),
            }),
            Change::DeleteJob(record.owner.clone()),
        ];
        if written {
            changes.push(Change::DeleteInstalled(record.owner.clone()));
        }
        self.remove_after(record, &changes, Cause::WithdrawPending)
    }

    /// Roll the install back: no record (deleted first when it was written), then the files go.
    fn roll_back(&self, record: &JobRecord, written: bool, cause: Cause) -> JobFailure {
        let mut changes = vec![Change::DeleteJob(record.owner.clone())];
        if written {
            changes.push(Change::DeleteInstalled(record.owner.clone()));
        }
        self.remove_after(record, &changes, cause)
    }

    /// Write `changes` in ONE write, and only then remove the files. When the write fails the files stay, so the store and the
    /// system still agree.
    fn remove_after(&self, record: &JobRecord, changes: &[Change], cause: Cause) -> JobFailure {
        if let Err(fault) = self.ports.store.write(changes) {
            return JobFailure::from(fault);
        }
        JobFailure {
            cause,
            files_stayed: self.ports.system.remove(&record.owner).err(),
        }
    }
}
