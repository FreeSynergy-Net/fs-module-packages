//! Pattern: Visitor - writes the entries the reader of `fs-format-targz` gives out below one new folder. The permission bits are
//! ours: a folder gets the default of the system, a file `755` when the archive says it can be run and `644` otherwise, so an
//! archive can never make a tree that cannot be taken away. Everything else (paths, links, bounds, duplicates) is refused by the
//! reader before an entry reaches this file.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;
use std::path::Path;

use fs_format_targz::{Kind, Limits, Refusal, read};

/// Unpacks `bytes` of the package `name` into `dest`; `stop` is asked between the entries. A file that is there already is never
/// overwritten (`create_new`): the folder is always a fresh one.
///
/// # Errors
/// The refusal of the reader, or the disk.
pub(crate) fn unpack_into(
    bytes: &[u8],
    name: &str,
    dest: &Path,
    stop: &dyn Fn() -> bool,
) -> Result<(), Refusal> {
    // The folder is always a fresh one: its name is predictable, so one that is there already (a link, a folder of another process) is refused.
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(dest)?;
    read(
        bytes,
        name,
        Limits::default(),
        stop,
        &mut |rel, kind, body| {
            let target = dest.join(rel);
            match kind {
                Kind::Folder => fs::create_dir_all(&target)?,
                Kind::File { runnable } => {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut file = fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&target)?;
                    std::io::copy(body, &mut file)?;
                    drop(file);
                    crate::platform::file_mode(&target, runnable)?;
                }
            }
            Ok(())
        },
    )
}

#[cfg(test)]
#[path = "unpack_tests.rs"]
mod tests;
