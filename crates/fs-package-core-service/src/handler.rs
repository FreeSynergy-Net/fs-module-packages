//! Pattern: Template Method – the order of a call (fail closed, the first refusal ends it): the word of the module contract (`hello`)
//! or the command `package.install`; for the command the write grant of the verified call, the job, the install, then the installed
//! record, written as the person who asked. An install by plan has the record only when the helper reported (see `helper`): without a helper only a plan exists and the job ends `Planned`.
//!
//! What is left when the record is not written: the install is NOT undone (the files stay placed, the own-files target has no way back
//! that is safe at this point), the job ends `Refused("record-not-written")` and the answer is that refusal with the keeper's code in its
//! detail, so the caller sees an install that is on the disk and not on record. Nothing is hidden: asking again installs the same
//! version again (a second install of an offer is allowed) and writes the record.

use fs_core_command::{Command, decode};
use fs_core_connector::{Answer, Handler};
use fs_core_contract::{Word, split_call};
use fs_core_door_client::Verified;

use crate::answer::{hello, installed, planned, refused};
use crate::helper::HelperFinish;
use crate::installer::{Installed, Installer};
use crate::jobs::{Jobs, State};
use crate::record::{InstalledFacts, RecordPort};
use crate::word::offer_of;

/// The handler of the module socket.
pub struct ServiceHandler {
    installer: Installer,
    records: Box<dyn RecordPort>,
    jobs: Jobs,
    helper: Option<HelperFinish>,
}

/// The code word of an install whose files are placed and whose record could not be written.
pub const RECORD_NOT_WRITTEN: &str = "record-not-written";

impl ServiceHandler {
    /// A handler over its installer and the keeper of the installed record, with an empty job table.
    #[must_use]
    pub fn new(installer: Installer, records: Box<dyn RecordPort>) -> Self {
        Self {
            installer,
            records,
            jobs: Jobs::default(),
            helper: None,
        }
    }

    /// An install by plan is finished by the elevated helper (the report path): the job ends `Done` and the record is written only
    /// when the helper ended with exit 0 and the package system names the version. Without it an install by plan stays `Planned`.
    #[must_use]
    pub fn with_helper(mut self, helper: HelperFinish) -> Self {
        self.helper = Some(helper);
        self
    }

    /// Writes the installed record as the person who asked and ends the job.
    fn record(&self, job: usize, call: &Verified, done: &Installed) -> Answer {
        let facts = InstalledFacts {
            package: &done.package,
            version: &done.version,
            digest: &done.digest,
        };
        // the stamp of the caller goes through: the record is written as the person who asked
        if let Err(no) = self.records.installed(call, &facts) {
            self.jobs.end(job, State::Refused(RECORD_NOT_WRITTEN));
            return refused(RECORD_NOT_WRITTEN, Some(&no.code));
        }
        self.jobs.end(job, State::Done);
        installed(&done.package, &done.version)
    }

    /// The job table.
    #[must_use]
    pub const fn jobs(&self) -> &Jobs {
        &self.jobs
    }

    fn command(&self, call: &Verified, command: &Command) -> Answer {
        let Some(offer) = offer_of(command) else {
            return refused("bad-call", None);
        };
        // an install writes: a stamp that is only fit for reading, or a door heard too long ago, is declined at once
        if call.write().is_err() {
            return Answer::Refused("writes-stopped");
        }
        let Some(job) = self.jobs.start(offer) else {
            return refused("install-running", None);
        };
        match self.installer.install(offer) {
            // an install by plan without a helper: only the plan exists and the helper may never run, so NO installed record and the
            // job is `Planned`
            Ok(done) if done.plan.is_some() && self.helper.is_none() => {
                self.jobs.end(job, State::Planned);
                let id = done.plan.map(|id| id.to_hex()).unwrap_or_default();
                planned(&done.package, &done.version, &id)
            }
            // an install by plan with the helper: the record only after the helper's exit 0 AND the system naming the version
            Ok(done) if done.plan.is_some() => {
                let (Some(helper), Some(plan)) = (&self.helper, done.plan) else {
                    return refused("bad-call", None);
                };
                match helper.finish(&done.package, &done.version, plan) {
                    Ok(()) => self.record(job, call, &done),
                    Err(no) => {
                        self.jobs.end(job, State::Refused(no.code));
                        refused(no.code, no.detail.as_deref())
                    }
                }
            }
            Ok(done) => self.record(job, call, &done),
            Err(no) => {
                self.jobs.end(job, State::Refused(no.code));
                refused(no.code, no.detail.as_deref())
            }
        }
    }
}

impl Handler<Verified> for ServiceHandler {
    fn handle(&self, call: &Verified, body: &[u8]) -> Answer {
        if let Ok(command) = decode(body) {
            return self.command(call, &command);
        }
        match split_call(body) {
            Ok((Word::Hello, _)) => hello(),
            _ => Answer::Refused("word-unknown"),
        }
    }
}
