//! A privilege that always agrees and writes down every elevated run.
//!
//! Pattern: Test Double (spy) - the person agrees, the pretended tool changes the pretended system through the closure of the kind.
//! The run fails, or times out, on request, and then changes nothing. Written with AI help (Claude Sonnet 5.5).
use std::fs;
use std::sync::{Arc, Mutex};

use crate::{Argument, ElevatedRun, Ended, Finished, OsRefusal, Privilege};

/// What one elevated run was: the tool, its arguments (as received and as typed) and what the file it was handed held then.
#[derive(Clone, Debug)]
pub struct Ran {
    /// The path of the tool.
    pub program: String,
    /// The arguments as the tool received them.
    pub args: Vec<String>,
    /// The arguments as they were typed.
    pub typed: Vec<Argument>,
    /// The bytes of the first argument that is an absolute path, as they were at that time.
    pub file: Option<Vec<u8>>,
}

/// How the pretended run ends.
#[derive(Clone, Copy, Default)]
enum End {
    #[default]
    Works,
    Fails,
    TimesOut,
}

/// The kind's change of its pretended system, given the arguments of one run that worked.
type Change = Box<dyn Fn(&[String]) + Send + Sync>;

/// The privilege of the host in a test: the person ALWAYS agrees. A test double, never to be reached from a normal dependency (the
/// feature `kit` belongs to `[dev-dependencies]` only; `tests/kit_only_in_dev.rs` checks it).
pub struct Agreeing {
    ran: Arc<Mutex<Vec<Ran>>>,
    end: Mutex<End>,
    change: Change,
}

impl Agreeing {
    /// A privilege whose runs that work call `change` with their arguments (to change the pretended system of the kind).
    #[must_use]
    pub fn new(change: impl Fn(&[String]) + Send + Sync + 'static) -> Self {
        Self {
            ran: Arc::new(Mutex::new(Vec::new())),
            end: Mutex::new(End::Works),
            change: Box::new(change),
        }
    }

    /// The next runs fail (anything but 0) and change nothing.
    ///
    /// # Panics
    /// When another thread panicked while it held the state.
    pub fn fail(&self) {
        *self.end.lock().unwrap() = End::Fails;
    }

    /// The next runs time out and change nothing.
    ///
    /// # Panics
    /// When another thread panicked while it held the state.
    pub fn time_out(&self) {
        *self.end.lock().unwrap() = End::TimesOut;
    }

    /// What was run with root rights, in order.
    ///
    /// # Panics
    /// When another thread panicked while it held the state.
    #[must_use]
    pub fn ran(&self) -> Vec<Ran> {
        self.ran.lock().unwrap().clone()
    }
}

impl Privilege for Agreeing {
    fn ask(&self, run: &ElevatedRun) -> Result<Finished, OsRefusal> {
        let args: Vec<String> = run
            .arguments()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let file = args
            .iter()
            .find(|a| a.starts_with('/'))
            .and_then(|path| fs::read(path).ok());
        self.ran.lock().unwrap().push(Ran {
            program: run.program().path().to_string_lossy().into_owned(),
            args: args.clone(),
            typed: run.typed_arguments().to_vec(),
            file,
        });
        let end = *self.end.lock().unwrap();
        match end {
            End::TimesOut => Ok(Finished::silent(Ended::TimedOut)),
            End::Fails => Ok(Finished::silent(Ended::Failed)),
            End::Works => {
                (self.change)(&args);
                Ok(Finished::silent(Ended::Succeeded))
            }
        }
    }
}
