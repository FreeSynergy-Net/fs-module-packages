//! The ONE place where a tool of the system becomes trusted: the code reads the files itself.
//!
//! TEMPORARY (places-free minimum): this is the `trust_system_tool` of `prove.rs` of the frozen fs-kernel-os 0.10.0 without its
//! `Places` trait. The two lists the old code read from `places.system()` (the `tools` anchors and the closed `elevatable` list of
//! exact paths) are PARAMETERS the caller kind hands over; the rules and the walk are unchanged. It stays until the OS crate of the
//! new core has trusted paths; then this module moves there in one wave. `trust_program`, `declare_binary`, `trust_declared` and the
//! person's program folder are NOT ported (they need the places and the own home).
//!
//! Pattern: Specification (a fixed list of rules) as FUNCTIONS, not as trait methods. A [`TrustedProgram`] is minted here and nowhere
//! else (its constructor is crate-private), and the facts come from a walk of the real path, level by level, never from a method a
//! family could override: a caller hands over DATA (the anchors and the closed list), the rules and the reading are this crate's.
//!
//! The rules, in this order: the path is absolute and climbs nowhere; it is not below a place that is never trusted (the temporary
//! and device places, a code floor); it lies below a tools anchor AND below the tool floor; it is no shell, interpreter or launcher by
//! name and it is on the closed list; then the walk: NO link at any level, nobody but the owner (and root) may write to the file or to
//! a folder on its way, every level is owned by root, and the file is a regular file; last, the file is no launcher by identity. The
//! facts of the checked file (device, inode) stay in the result.

use std::path::{Component, Path, PathBuf};

use crate::{Anchor, PlaceRefusal, ProgramOrigin, TrustedProgram};

/// Places that are never trusted, whatever a family says (a code floor): where others can put files, and the system's own virtual
/// folders.
const NEVER: &[&str] = &["/tmp", "/var/tmp", "/dev", "/proc", "/sys", "/run"];

/// Where the TOOLS of the system may live (an ALLOW floor in code, per OS): the caller's anchors are intersected with it, so a caller
/// that names `/` or `/home` still proves nothing outside. Linux and Android; another system has no floor yet and so trusts nothing.
#[cfg(any(target_os = "linux", target_os = "android"))]
const TOOL_FLOOR: &[&str] = &["/usr", "/bin", "/sbin"];
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const TOOL_FLOOR: &[&str] = &[];

/// Names that are NEVER run elevated, whatever a family lists (a backstop of the code, not the control: the control is the family's
/// closed list): shells, interpreters and launchers that turn one prompt into any command.
const LAUNCHERS: &[&str] = &[
    "sh",
    "bash",
    "dash",
    "zsh",
    "ksh",
    "csh",
    "tcsh",
    "fish",
    "ash",
    "env",
    "perl",
    "ruby",
    "node",
    "lua",
    "busybox",
    "sudo",
    "su",
    "doas",
    "pkexec",
    "nice",
    "nohup",
    "timeout",
    "xargs",
    "setsid",
    "chroot",
    "unshare",
    "nsenter",
    "flock",
    "awk",
    "gawk",
    "find",
    "tclsh",
    "wish",
    "expect",
    "runuser",
    "setpriv",
    "capsh",
    "stdbuf",
    "ionice",
    "taskset",
    "chrt",
    "script",
    "watch",
    "make",
    "pwsh",
    "systemd-run",
    "run0",
    "strace",
    "gdb",
];

/// Interpreter families: every name that STARTS with one of these words is a launcher (`perl5.36`, `ruby3.2`, `lua5.4`, `nodejs`,
/// `php8.2`, `python3.12`).
const LAUNCHER_PREFIXES: &[&str] = &["perl", "ruby", "lua", "node", "php", "python"];

/// Whether the file name is a shell, an interpreter or a launcher (`python3.12` is one: every name that starts with `python`).
fn is_launcher(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_none_or(|name| {
            LAUNCHER_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
                || LAUNCHERS.contains(&name)
        })
}

/// Which owners a level of the walk may have. Only the system's tools are proved here (`RootOrThisUser` of the old crate belonged to
/// `trust_program`, which is not ported).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owners {
    /// Root only (the system's tools).
    RootOnly,
}

/// Proves `path` to be a tool of the SYSTEM that may be elevated (never started as a person's program): ON the caller's closed list
/// of elevatable tools (`elevatable`, exact paths; a tool that is not listed is refused however harmless its name), not a shell,
/// interpreter or launcher by name (even when listed), below a tools place of the caller (`tools`) and the tool floor, every level
/// owned by root.
///
/// TEMPORARY: the two lists are the data the caller kind hands over (in fs-kernel-os 0.10.0 they came from `places.system()`), until
/// the OS crate of the new core has trusted paths.
///
/// # Errors
/// The first rule that does not hold, as a [`PlaceRefusal`].
pub fn trust_system_tool(
    tools: &[Anchor],
    elevatable: &[PathBuf],
    path: &Path,
) -> Result<TrustedProgram, PlaceRefusal> {
    let anchors: Vec<&Anchor> = tools.iter().collect();
    let floor = Floor {
        system: TOOL_FLOOR,
        person: None,
    };
    prove(
        path,
        &anchors,
        &floor,
        Some(elevatable),
        Owners::RootOnly,
        ProgramOrigin::SystemTool,
    )
}

/// The ALLOW floor of one proof: the system places and, for a program of ours, the one program folder of the person (always `None`
/// here: only system tools are proved).
struct Floor<'a> {
    system: &'a [&'a str],
    person: Option<&'a Path>,
}

impl Floor<'_> {
    fn holds(&self, path: &Path) -> bool {
        self.system.iter().any(|root| path.starts_with(root))
            || self.person.is_some_and(|root| path.starts_with(root))
    }
}

fn prove(
    path: &Path,
    anchors: &[&Anchor],
    floor: &Floor<'_>,
    listed: Option<&[PathBuf]>,
    owners: Owners,
    origin: ProgramOrigin,
) -> Result<TrustedProgram, PlaceRefusal> {
    if !path.is_absolute() {
        return Err(PlaceRefusal::NotAbsolute);
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(PlaceRefusal::Outside);
    }
    if NEVER.iter().any(|never| path.starts_with(never)) {
        return Err(PlaceRefusal::Outside);
    }
    // Both must hold: the caller's anchors AND the floor of the code (a caller cannot widen it).
    if !floor.holds(path) || !anchors.iter().any(|anchor| anchor.holds(path)) {
        return Err(PlaceRefusal::Outside);
    }
    // Elevation: the CONTROL is the caller's closed list of exact paths; the name floor and the identity floor are the backstop behind it.
    if let Some(list) = listed {
        if is_launcher(path) {
            return Err(PlaceRefusal::Launcher);
        }
        if !list.iter().any(|entry| entry == path) {
            return Err(PlaceRefusal::NotListed);
        }
    }
    let identity = walk::check(path, owners == Owners::RootOnly, Path::new("/"))?;
    if listed.is_some() && walk::is_launcher_file(identity) {
        return Err(PlaceRefusal::Launcher);
    }
    Ok(TrustedProgram::new(
        path.to_path_buf(),
        origin,
        Some(identity),
    ))
}

#[cfg(unix)]
mod walk;

/// Where this system has no reader of the facts yet, nothing is trusted (fail closed). The Windows reader is a card.
#[cfg(not(unix))]
mod walk {
    use std::path::Path;

    use crate::{FileIdentity, PlaceRefusal};

    pub(super) fn check(_: &Path, _: bool, _: &Path) -> Result<FileIdentity, PlaceRefusal> {
        Err(PlaceRefusal::Unreadable)
    }

    pub(super) fn is_launcher_file(_: FileIdentity) -> bool {
        true
    }
}

#[cfg(all(test, unix))]
mod identity_tests;

#[cfg(all(test, unix))]
mod walk_tests;
