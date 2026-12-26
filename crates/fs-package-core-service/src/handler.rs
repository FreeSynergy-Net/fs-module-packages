//! Pattern: Template Method – the order of a call (fail closed, the first refusal ends it): the word of the module contract (`hello`)
//! or the command `package.install`; for the command the write grant of the verified call, the job, then the install.

use fs_core_command::{Command, decode};
use fs_core_connector::{Answer, Handler};
use fs_core_contract::{Word, split_call};
use fs_core_door_client::Verified;

use crate::answer::{hello, installed, refused};
use crate::installer::Installer;
use crate::jobs::{Jobs, State};
use crate::word::offer_of;

/// The handler of the module socket.
pub struct ServiceHandler {
    installer: Installer,
    jobs: Jobs,
}

impl ServiceHandler {
    /// A handler over its installer, with an empty job table.
    #[must_use]
    pub fn new(installer: Installer) -> Self {
        Self {
            installer,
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
        match self.installer.install(offer) {
            Ok(done) => {
                self.jobs.end(job, State::Done);
                installed(&done.package, &done.version)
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
