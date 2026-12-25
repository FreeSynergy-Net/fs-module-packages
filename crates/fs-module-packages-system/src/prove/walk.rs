//! The unix reader of the facts of a path: every level from the root by lstat, never a link.
//!
//! Pattern: Strategy (per platform) - the unix walk behind `trust_program`; other targets refuse in `prove.rs`.

use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use crate::{FileIdentity, PlaceRefusal};

/// Reads every level of `path` from the root (`lstat`, no link followed) and refuses the first level that breaks a rule.
/// `from` is the first level that is read (the root in production; a test starts below a folder it owns).
pub(super) fn check(
    path: &Path,
    root_only: bool,
    from: &Path,
) -> Result<FileIdentity, PlaceRefusal> {
    let me = rustix::process::geteuid().as_raw();
    let mut level = std::path::PathBuf::new();
    let mut last = None;
    for part in path.components() {
        level.push(part);
        if !level.starts_with(from) {
            continue;
        }
        let meta = fs::symlink_metadata(&level).map_err(|_| PlaceRefusal::Unreadable)?;
        if meta.file_type().is_symlink() {
            return Err(PlaceRefusal::LinkOnTheWay);
        }
        if meta.mode() & 0o022 != 0 {
            return Err(PlaceRefusal::WritableByOthers);
        }
        let owner = meta.uid();
        let fine = owner == 0 || (!root_only && owner == me);
        if !fine {
            return Err(if root_only {
                PlaceRefusal::NotOwnedByRoot
            } else {
                PlaceRefusal::NotOwnedByUs
            });
        }
        last = Some(meta);
    }
    let meta = last.ok_or(PlaceRefusal::Unreadable)?;
    if !meta.is_file() {
        return Err(PlaceRefusal::Unreadable);
    }
    Ok(FileIdentity {
        device: meta.dev(),
        inode: meta.ino(),
    })
}

/// LIMIT (card N8, documented): only the five folders of `FOLDERS` are searched for launchers by identity; a launcher that lives
/// elsewhere, or a listed path outside those folders, is caught by the NAME floor and the closed list, not by identity.
///
/// Whether the checked file IS one of the well-known launchers by identity (device and inode): a renamed one or a hard link to
/// `sh`, `env`, `python3` ... is the same file under another name. The launchers are looked up by name in the standard folders.
pub(super) fn is_launcher_file(identity: FileIdentity) -> bool {
    const FOLDERS: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/usr/local/bin"];
    super::LAUNCHERS
        .iter()
        .chain(&["python3", "python"])
        .any(|name| {
            FOLDERS.iter().any(|folder| {
                fs::metadata(std::path::Path::new(folder).join(name))
                    .is_ok_and(|meta| meta.dev() == identity.device && meta.ino() == identity.inode)
            })
        })
}
