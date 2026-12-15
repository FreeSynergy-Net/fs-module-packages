//! Pattern: State - one install job: what was asked, where it stands, and whether it can still be stopped.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fs_kernel_catalogs::software::{PackageName, Provenance};
use fs_package::{Reason, Watch};

/// A reason as one line: the text key, then its values.
pub(crate) fn said(stop: &Reason) -> String {
    let mut text = stop.code().to_owned();
    for value in stop.args() {
        text.push(' ');
        text.push_str(value);
    }
    text
}

/// The name of a job.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct JobId(pub(crate) String);

/// Where a job stands. The words are written here and nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Progress {
    Running,
    Done,
    Cancelled,
    /// The reason: a text key and its values.
    Failed(String),
    /// A later step failed and the system was put back with `package.restore`; the reason of the failed step.
    Restored(String),
    /// A later step failed and the way back failed too: the state of the system is unknown, a person repairs it.
    RestoreFailed(String),
}

impl Progress {
    pub(crate) fn of(stop: &Reason) -> Self {
        match stop.code() {
            "cancelled" => Self::Cancelled,
            "restored" => Self::Restored(said(stop)),
            "restore-failed" => Self::RestoreFailed(said(stop)),
            _ => Self::Failed(said(stop)),
        }
    }

    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
            Self::Failed(_) => "failed",
            Self::Restored(_) => "restored",
            Self::RestoreFailed(_) => "restore-failed",
        }
    }

    pub(crate) fn reason(&self) -> &str {
        match self {
            Self::Failed(why) | Self::Restored(why) | Self::RestoreFailed(why) => why,
            Self::Running | Self::Done | Self::Cancelled => "",
        }
    }

    /// From the two stored words; a word nobody wrote is a failure, never "done".
    pub(crate) fn read(word: &str, reason: &str) -> Self {
        [
            Self::Running,
            Self::Done,
            Self::Cancelled,
            Self::Restored(reason.to_owned()),
            Self::RestoreFailed(reason.to_owned()),
        ]
        .into_iter()
        .find(|p| p.word() == word)
        .unwrap_or_else(|| Self::Failed(reason.to_owned()))
    }
}

/// One job as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) id: JobId,
    pub(crate) package: PackageName,
    /// The command key that was asked.
    pub(crate) command: String,
    pub(crate) progress: Progress,
    /// Where the offer came from, once the catalog answered. For audit; it proves nothing.
    pub(crate) from: Option<Provenance>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Stopped,
    Committed,
}

/// The stop of one running job. Either the person stops it, or the system gets the command: never both.
#[derive(Debug, Clone)]
pub(crate) struct Stoppable(Arc<Mutex<Phase>>);

impl Stoppable {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(Phase::Open)))
    }

    fn phase(&self) -> MutexGuard<'_, Phase> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn leave_open(&self, to: Phase) -> bool {
        let mut phase = self.phase();
        if *phase == Phase::Open {
            *phase = to;
        }
        *phase == to
    }

    /// False: the system already works, nothing stops it.
    pub(crate) fn stop(&self) -> bool {
        self.leave_open(Phase::Stopped)
    }

    /// Asked right before the command to the system.
    ///
    /// # Errors
    /// `cancelled`.
    pub(crate) fn commit(&self) -> Result<(), Reason> {
        if self.leave_open(Phase::Committed) {
            Ok(())
        } else {
            Err(Reason::new("cancelled"))
        }
    }
}

impl Watch for Stoppable {
    fn progress(&self, _: u64, _: u64) {}

    fn cancelled(&self) -> bool {
        *self.phase() == Phase::Stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_back_has_its_own_words() {
        let restored = Progress::of(&Reason::new("restored").with("installed-but-not-recorded"));
        assert_eq!(restored.word(), "restored");
        assert_eq!(restored.reason(), "restored installed-but-not-recorded");
        let broken = Progress::of(&Reason::new("restore-failed").with("restore-not-served"));
        assert_eq!(broken.word(), "restore-failed");
    }

    #[test]
    fn a_stored_word_reads_back_and_an_unknown_one_is_a_failure() {
        for p in [
            Progress::Running,
            Progress::Done,
            Progress::Cancelled,
            Progress::Restored("why".into()),
            Progress::RestoreFailed("why".into()),
        ] {
            let reason = p.reason().to_owned();
            assert_eq!(Progress::read(p.word(), &reason), p);
        }
        assert_eq!(
            Progress::read("nonsense", "x"),
            Progress::Failed("x".into())
        );
    }
}
