//! The one elevated tool of this kind: `apt-get`.
//!
//! Pattern: Facade over the trusted-program part of the node - the tool is a CONSTANT of this kind, never a setting, a request or a
//! peer; the part judges it against the compiled list of its family. The tool is judged on every run; the run is built from typed
//! arguments only. Written with AI help (Claude Sonnet 5.5).

use std::path::Path;

use fs_core_os::{
    Answer, Argument, ElevatedRun, Ended, OsRefusal as Refusal, RootRun, TrustedTool,
};

/// The tool of this kind, a constant: `/usr/bin` is named, never `/bin` (a link on a usr-merged system, which the judgement refuses).
pub(crate) const APT: &str = "/usr/bin/apt-get";

/// The judgement of `apt-get` by `trust` (the trusted-program part of the node); a refusal is `CannotProve` with its code.
pub(crate) fn prove(trust: fn(&Path) -> Answer<TrustedTool>) -> Result<TrustedTool, Refusal> {
    trust(Path::new(APT)).map_err(|refused| Refusal::cannot_prove(refused.code()))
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
        Ended::Failed => Err(Refusal::failed("apt-get failed")),
        _ => Err(Refusal::failed("apt-get did not end")),
    }
}
