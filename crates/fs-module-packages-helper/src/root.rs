//! The privilege of the helper: it IS root already, so the run starts at once, with no second prompt.
//!
//! Pattern: Strategy (`Privilege`) over the standard process start - the only thing run here is an `ElevatedRun`, so the closed flag list of
//! the OS part, the judged tool and the typed arguments all hold. The tool is judged AGAIN from the root and then started THROUGH the
//! judged handle (`/proc/self/fd/<n>`, the name of the tool as `argv[0]`), never by its path again, the environment is cleared to two fixed words, the input is
//! closed, and the output is read into bounded buffers while the run goes on. A run that passes the time bound is ended.

use std::ffi::OsString;
use std::io::Read;
use std::os::fd::AsRawFd as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use fs_core_os::{ElevatedRun, Ended, Finished, OsRefusal, Privilege, TailBuffer, this_node};

/// The longest a package run may take (a large install with many dependencies); after it the run is ended and says `TimedOut`.
pub const RUN_LIMIT: Duration = Duration::from_mins(30);

/// The environment of the run: nothing of the caller's, only a fixed path and the plain language.
const PATH: &str = "/usr/sbin:/usr/bin";
const LANGUAGE: &str = "C";

/// The privilege of a process that already has the rights.
#[derive(Clone, Copy, Debug, Default)]
pub struct DirectRoot {
    limit: Option<Duration>,
}

impl DirectRoot {
    /// A direct privilege with the standard time bound.
    #[must_use]
    pub const fn new() -> Self {
        Self { limit: None }
    }

    /// The same with another bound (the rows use a short one).
    #[must_use]
    pub const fn with_limit(limit: Duration) -> Self {
        Self { limit: Some(limit) }
    }
}

impl Privilege for DirectRoot {
    fn ask(&self, run: &ElevatedRun) -> Result<Finished, OsRefusal> {
        let node = this_node();
        // the same list, the same floor, from the root, right before the start by path
        node.trusted_program()
            .recheck_tool(run.program())
            .map_err(|_| OsRefusal::forbidden("the tool is no longer the judged one"))?;
        // started THROUGH the judged handle (the descriptor stays open in this process; the child resolves it before it executes), never
        // by the path again: nobody can put another file at the path between the judging and the start
        let through = PathBuf::from(format!(
            "/proc/self/fd/{}",
            run.program().handle().as_raw_fd()
        ));
        execute(
            &through,
            Some(run.program().identity().path()),
            run.arguments(),
            self.limit.unwrap_or(RUN_LIMIT),
        )
    }
}

/// Starts `program` with `arguments` and the fixed environment, waits at most `limit`, and answers how it ended with its bounded output.
pub(crate) fn execute(
    program: &Path,
    name: Option<&Path>,
    arguments: &[OsString],
    limit: Duration,
) -> Result<Finished, OsRefusal> {
    let mut command = Command::new(program);
    if let Some(name) = name {
        command.arg0(name);
    }
    let mut child = command
        .args(arguments)
        .env_clear()
        .env("PATH", PATH)
        .env("LC_ALL", LANGUAGE)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| OsRefusal::failed("the tool did not start"))?;
    let out = child.stdout.take().map(drain);
    let err = child.stderr.take().map(drain);
    let started = Instant::now();
    let (ended, code) = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break (
                    if status.success() {
                        Ended::Succeeded
                    } else {
                        Ended::Failed
                    },
                    status.code(),
                );
            }
            Ok(None) if started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                break (Ended::TimedOut, None);
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => return Err(OsRefusal::failed("the run cannot be waited for")),
        }
    };
    let mut tail = TailBuffer::new();
    for stream in [out, err].into_iter().flatten() {
        if let Ok(bytes) = stream.join() {
            tail.push(&bytes);
        }
    }
    Ok(Finished::new(ended, code, tail.finish()))
}

/// Reads a stream to its end in its own thread, so a program that fills a pipe never blocks. Only the last bytes are kept.
fn drain<R: Read + Send + 'static>(mut stream: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut chunk = [0_u8; 8192];
        let cap = fs_core_os::BUFFER_BYTES;
        while let Ok(read) = stream.read(&mut chunk) {
            if read == 0 {
                break;
            }
            kept.extend_from_slice(&chunk[..read]);
            if kept.len() > cap {
                kept.drain(..kept.len() - cap);
            }
        }
        kept
    })
}

#[cfg(test)]
mod test_execute {
    //! Rows of the start itself on harmless programs of the system (the judging of the tool is the OS part's and has its own rows).
    //!
    //! Pattern: Black box on real processes - a run that works, one that fails, one that never ends and one that never stops talking.
    use super::*;

    fn go(program: &str, args: &[&str], limit: Duration) -> Finished {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        execute(Path::new(program), None, &args, limit).expect("a run")
    }

    #[test]
    fn a_run_that_works_ends_succeeded_with_its_code() {
        let done = go("/usr/bin/true", &[], Duration::from_secs(10));
        assert_eq!(done.ended(), Ended::Succeeded);
        assert_eq!(done.exit_code(), Some(0));
    }

    #[test]
    fn a_run_that_fails_ends_failed_and_is_no_timeout() {
        let done = go("/usr/bin/false", &[], Duration::from_secs(10));
        assert_eq!(done.ended(), Ended::Failed);
        assert_eq!(done.exit_code(), Some(1));
    }

    #[test]
    fn a_run_that_never_ends_is_ended_after_the_bound_and_says_timed_out() {
        let started = Instant::now();
        let done = go("/usr/bin/sleep", &["30"], Duration::from_millis(200));
        assert_eq!(done.ended(), Ended::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_run_that_never_stops_talking_keeps_only_a_bounded_tail() {
        let done = go("/usr/bin/yes", &[], Duration::from_millis(300));
        assert_eq!(done.ended(), Ended::TimedOut);
        assert!(done.output().to_string().len() <= fs_core_os::MAX_BYTES * 4);
    }

    #[test]
    fn the_run_starts_with_none_of_the_environment_of_the_caller() {
        // `env` prints what it received: only the two fixed words
        let done = go("/usr/bin/env", &[], Duration::from_secs(10));
        let text = done.output().to_string();
        let mut lines: Vec<&str> = text.lines().collect();
        lines.sort_unstable();
        assert_eq!(lines, ["LC_ALL=C", "PATH=/usr/sbin:/usr/bin"]);
    }

    #[test]
    fn a_program_started_through_a_kept_handle_runs_and_sees_its_own_name() {
        // `/proc/self/fd/<n>` of an open file of `true` stands for the judged handle; `argv[0]` is the name of the tool
        let kept = std::fs::File::open("/usr/bin/true").expect("a file");
        let through = PathBuf::from(format!("/proc/self/fd/{}", kept.as_raw_fd()));
        let done = execute(
            &through,
            Some(Path::new("/usr/bin/true")),
            &[],
            Duration::from_secs(10),
        )
        .expect("a run");
        assert_eq!(done.ended(), Ended::Succeeded);
    }

    #[test]
    fn a_program_that_is_not_there_does_not_start() {
        assert!(
            execute(
                Path::new("/nonexistent/tool"),
                None,
                &[],
                Duration::from_secs(1)
            )
            .is_err()
        );
    }
}
