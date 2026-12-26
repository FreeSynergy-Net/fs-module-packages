//! One removal of a package, with the withdraw of its programs.
//!
//! Pattern: Process Manager. The word goes BEFORE the files: the flows are surely gone before their program is. A refusal or no
//! answer within the time box keeps the package installed and the job fails (there is no force word); a refusal of the seat is the
//! notice "removal waits", so the owner can fix the seat and try again. The job holds the ONE lock to its end and then sends the
//! sync a hello asked meanwhile.
use crate::ports::Ports;
use crate::sync::release;
use crate::{Answer, CallContext, Cause, Change, JobFailure, JobKind, Owner, ParentCall, Reason};

/// The uninstaller of one package host.
pub struct Uninstaller<'a> {
    ports: Ports<'a>,
}

impl<'a> Uninstaller<'a> {
    /// The uninstaller behind `ports`.
    #[must_use]
    pub const fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// Remove `owner` for the job whose call is `parent`.
    ///
    /// # Errors
    /// [`JobFailure`]: on every failure the package is still installed.
    pub fn uninstall(&self, owner: &Owner, parent: ParentCall) -> Result<(), JobFailure> {
        let held = self.ports.store.lock().hold();
        let done = self.uninstall_held(owner, parent);
        release(self.ports, held);
        done
    }

    fn uninstall_held(&self, owner: &Owner, parent: ParentCall) -> Result<(), JobFailure> {
        let store = self.ports.store;
        let installed = store
            .installed()?
            .into_iter()
            .find(|record| record.owner == *owner)
            .ok_or_else(|| JobFailure::because(Cause::NotInstalled))?;
        let (record, changes) = self.ports.begin(owner, JobKind::Uninstall)?;
        store.write(&changes)?;
        let end_job = Change::DeleteJob(owner.clone());
        if installed.programs.is_some() {
            let context = CallContext::InsideJob { parent };
            let (generation, table) = (record.generation, record.table_generation);
            let host = self.ports.host;
            let cause = match self.ports.ask(record.started, &|| {
                host.uninstall(&context, owner, generation, table)
            }) {
                Answer::Accepted => None,
                Answer::Refused(Reason::NotYourSeat) => Some(Cause::RemovalWaits),
                Answer::Refused(reason) => Some(Cause::Refused(reason)),
                Answer::Unreachable => Some(Cause::Unreachable),
            };
            if let Some(cause) = cause {
                store.write(&[end_job])?;
                return Err(JobFailure::because(cause));
            }
        }
        if let Err(fault) = self.ports.system.remove(owner) {
            store.write(&[end_job])?;
            return Err(JobFailure {
                cause: Cause::System(fault.clone()),
                files_stayed: Some(fault),
            });
        }
        store.write(&[Change::DeleteInstalled(owner.clone()), end_job])?;
        Ok(())
    }
}
