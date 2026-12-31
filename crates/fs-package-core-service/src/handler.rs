//! Pattern: Template Method – the order of a call (fail closed, the first refusal ends it): the word of the module contract (`hello`)
//! or the command `package.install`; for the command the write grant of the verified call, the job, the install, then the installed
//! record (not for an install by plan: only a plan exists then, the job ends `Planned`), written as the person who asked.
//!
//! What is left when the record is not written: the install is NOT undone (the files stay placed, the own-files target has no way back
//! that is safe at this point), the job ends `Refused("record-not-written")` and the answer is that refusal with the keeper's code in its
//! detail, so the caller sees an install that is on the disk and not on record. Nothing is hidden: asking again installs the same
//! version again (a second install of an offer is allowed) and writes the record.

use fs_connection_local::{Answer, Handler};
use fs_connection_local_contract::{Word, split_call};
use fs_core_command::{Command, decode};
use fs_door_client::Verified;

use crate::answer::{hello, installed, planned, refused};
use crate::installer::Installer;
use crate::jobs::{Jobs, State};
use crate::program_read::{MISSING, ProgramFact, read_installed};
use crate::record::{InstalledFacts, RecordPort};
use crate::word::offer_of;

/// The handler of the module socket.
pub struct ServiceHandler {
    installer: Installer,
    records: Box<dyn RecordPort>,
    jobs: Jobs,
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
        }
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
        match self.installer.install(call, offer) {
            // an install by plan: only the plan exists and the helper may never run, so NO installed record and the job is `Planned`
            // (the record is written when the helper reports; that part is not built, see the CHECKLIST)
            Ok(done) if done.plan.is_some() => {
                self.jobs.end(job, State::Planned);
                let id = done.plan.map(|id| id.to_hex()).unwrap_or_default();
                let root = done.root();
                planned(&root.package, &root.version, &id)
            }
            Ok(done) => {
                // without a plan the closure is the asked offer alone (the installer refuses more)
                let root = done.root();
                // what the installed program file says (the start reads the record, never the file): a word when it is not there or not right
                let program = self
                    .installer
                    .program_folder(&root.package)
                    .map_or(ProgramFact::Word(MISSING), |folder| {
                        read_installed(&folder, &root.package, &root.version)
                    });
                let facts = InstalledFacts {
                    program: &program,
                    package: &root.package,
                    version: &root.version,
                    digest: &root.digest,
                };
                // the stamp of the caller goes through: the record is written as the person who asked
                if let Err(no) = self.records.installed(call, &facts) {
                    self.jobs.end(job, State::Refused(RECORD_NOT_WRITTEN));
                    return refused(RECORD_NOT_WRITTEN, Some(&no.code));
                }
                self.jobs.end(job, State::Done);
                installed(&root.package, &root.version)
            }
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
