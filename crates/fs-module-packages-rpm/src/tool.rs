//! The one elevated tool of this kind: `dnf`.
//!
//! Pattern: Facade over the trusted-program part of the node - the candidates are CONSTANTS of this kind, never a setting, a request
//! or a peer; the part judges each against the compiled list of its family. The tool is judged on every run; the run is built from
//! typed arguments only. `/usr/bin/dnf` is a link on every system (to `dnf5` or `dnf-3`), which the judgement refuses; the real files
//! are named. Written with AI help (Claude Sonnet 5.5).

use std::path::Path;

use fs_core_os::{
    Answer, Argument, ElevatedRun, Ended, OsRefusal as Refusal, RootRun, TrustedTool,
};

/// The real files of `dnf`, a constant: the first one the part accepts is the tool (`dnf5` on a current system, `dnf-3` on an older one).
pub(crate) const DNF: [&str; 2] = ["/usr/bin/dnf5", "/usr/bin/dnf-3"];

/// The judgement of `dnf` by `trust` (the trusted-program part of the node). Several candidates are tried in order; when none is
/// judged trusted the refusal is `CannotProve` with the code of the first.
pub(crate) fn prove(trust: fn(&Path) -> Answer<TrustedTool>) -> Result<TrustedTool, Refusal> {
    let mut first = None;
    for candidate in DNF {
        match trust(Path::new(candidate)) {
            Ok(judged) => return Ok(judged),
            Err(refused) => {
                first.get_or_insert(refused.code());
            }
        }
    }
    Err(Refusal::cannot_prove(first.unwrap_or_default()))
}

/// ONE elevated run of `tool`, through the handle of this write step. Only a run that ended well is `Ok`: a failure, a timeout and
/// any ending this code does not know are refused.
pub(crate) fn run(
    tool: TrustedTool,
    arguments: Vec<Argument>,
    root: RootRun<'_>,
) -> Result<(), Refusal> {
    let run = ElevatedRun::new(tool, arguments)?;
    match root.run(&run)?.ended() {
        Ended::Succeeded => Ok(()),
        Ended::Failed => Err(Refusal::failed("dnf failed")),
        _ => Err(Refusal::failed("dnf did not end")),
    }
}
