//! The one elevated tool of this kind: `dnf`.
//!
//! Pattern: Facade over the proof of the system crate - the two lists `trust_system_tool` needs (the tools place and the closed list of
//! elevatable tools) are CONSTANTS of this kind, never a setting, a request or a peer. The tool is proved on every run; the run is built
//! from typed arguments only. `/usr/bin/dnf` is a link on every system (to `dnf5` or `dnf-3`), which the proof refuses; the real files
//! are named. Written with AI help (Claude Sonnet 5.5).

use std::path::{Path, PathBuf};

use fs_module_packages_system::{
    Anchor, Argument, ElevatedRun, Ended, OsRefusal as Refusal, RootRun, TrustedProgram,
    trust_system_tool,
};

/// The real files of `dnf`, a constant: the first one the proof accepts is the tool (`dnf5` on a current system, `dnf-3` on an older one).
pub(crate) const DNF: [&str; 2] = ["/usr/bin/dnf5", "/usr/bin/dnf-3"];

/// The place of the tools of this kind.
const TOOLS: &str = "/usr/bin";

/// The tools anchors handed to the proof: a constant of this kind.
pub(crate) fn tools() -> Result<Vec<Anchor>, Refusal> {
    Anchor::new(TOOLS)
        .map(|anchor| vec![anchor])
        .map_err(|e| Refusal::cannot_prove(&e.to_string()))
}

/// The closed list of elevatable tools handed to the proof: exactly the files of [`DNF`], a constant of this kind.
pub(crate) fn elevatable() -> Vec<PathBuf> {
    DNF.iter().map(PathBuf::from).collect()
}

/// The proof of `dnf`: the system crate walks the real file (below a tools place, no link, not writable by others, owned by root).
/// Several candidates are tried in order; when none is proved the refusal is the one of the first.
pub(crate) fn prove() -> Result<TrustedProgram, Refusal> {
    let (tools, list) = (tools()?, elevatable());
    let mut first = None;
    for candidate in DNF {
        match trust_system_tool(&tools, &list, Path::new(candidate)) {
            Ok(proved) => return Ok(proved),
            Err(refused) => {
                first.get_or_insert(refused.to_string());
            }
        }
    }
    Err(Refusal::cannot_prove(&first.unwrap_or_default()))
}

/// The run of `tool` with `arguments`. A proved tool has the identity of its file; the made-up tool of a test has none and is built
/// the way the kit builds it.
fn build(tool: TrustedProgram, arguments: Vec<Argument>) -> Result<ElevatedRun, Refusal> {
    #[cfg(test)]
    if tool.identity().is_none() {
        return ElevatedRun::made_up_for_kit(tool, arguments);
    }
    ElevatedRun::new(tool, arguments)
}

/// ONE elevated run of `tool`, through the handle of this write step. Only a run that ended well is `Ok`: a failure, a timeout and
/// any ending this code does not know are refused.
pub(crate) fn run(
    tool: TrustedProgram,
    arguments: Vec<Argument>,
    root: RootRun<'_>,
) -> Result<(), Refusal> {
    let run = build(tool, arguments)?;
    match root.run(&run)?.ended() {
        Ended::Succeeded => Ok(()),
        Ended::Failed => Err(Refusal::failed("dnf failed")),
        _ => Err(Refusal::failed("dnf did not end")),
    }
}
