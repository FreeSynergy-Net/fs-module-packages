//! Pattern: Template Method - the one switch of own-files: unpack beside, rename into place, record the list and the fact of the
//! way back, move the `current` link; and every step undone when a later one fails or the offer is taken back.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;
use std::io;
use std::path::Path;

use fs_core_os::OsRefusal;
use fs_core_value::CheckedName as _;
use fs_core_value::{PackageName, Version};

use crate::OwnFiles;
use crate::files_list::collect;
use crate::ledger::Ledger;
use crate::own_judge::stray;
use crate::told::{from_archive, from_io, stopped};
use crate::unpack::unpack_into;

/// A folder of this version is already there. It is trusted only when it is exactly what the archive holds (the same files with
/// the same checksums and permission bits, and nothing else). The same: `tmp` goes away and the folder stays. Not the same: the
/// new tree takes the place of the folder in two renames, and the changed one is removed after.
fn replace_if_changed(stop: &dyn Fn() -> bool, tmp: &Path, dest: &Path) -> Result<(), OsRefusal> {
    let fresh = collect(tmp).map_err(|e| from_io(&e))?;
    let same = collect(dest).is_ok_and(|have| have == fresh)
        && stray(dest, &fresh).is_ok_and(|s| s.is_empty());
    if same {
        return fs::remove_dir_all(tmp).map_err(|e| from_io(&e));
    }
    stopped(stop)?;
    swap(tmp, dest).map_err(|e| from_io(&e))
}

/// `tmp` takes the place of `dest`; a failed second rename puts the old folder back: the version is never left without a tree.
fn swap(tmp: &Path, dest: &Path) -> io::Result<()> {
    let old = dest.with_extension(format!("old{}", std::process::id()));
    let _ = fs::remove_dir_all(&old);
    fs::rename(dest, &old)?;
    if let Err(e) = fs::rename(tmp, dest) {
        let _ = fs::rename(&old, dest);
        return Err(e);
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

impl OwnFiles {
    /// Installs `bytes` as `name` `version`: unpacked from this buffer, which the caller has measured. `stop` is asked between the
    /// entries, before the unpacked folder takes its name and before the `current` link moves: a stop leaves the active version,
    /// its list and the folders as they were.
    pub(crate) fn unpack_and_switch(
        &self,
        name: &PackageName,
        version: Version,
        signer: &str,
        bytes: &[u8],
        source: &str,
        stop: &dyn Fn() -> bool,
    ) -> Result<(), OsRefusal> {
        stopped(stop)?;
        let name = name.as_str();
        let dest = self.dir(name, &version);
        let new = !dest.is_dir();
        // Unpack beside the target and rename: a half-unpacked version never exists under its name.
        let tmp = dest.with_extension(format!("tmp{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let unpacked = unpack_into(bytes, name, &tmp, stop)
            .map_err(|e| from_archive(&e))
            .and_then(|()| stopped(stop))
            .and_then(|()| {
                if new {
                    fs::rename(&tmp, &dest).map_err(|e| from_io(&e))
                } else {
                    replace_if_changed(stop, &tmp, &dest)
                }
            });
        if let Err(refused) = unpacked {
            let _ = fs::remove_dir_all(&tmp);
            return Err(refused);
        }
        let ledger = Ledger::new(&self.root, name);
        let before = ledger.snapshot();
        let replaces = self.replaces(name);
        let switched = ledger
            .record(&version.to_string(), source, signer, replaces)
            .and_then(|()| stopped(stop))
            .and_then(|()| self.point_current(name, &dest).map_err(|e| from_io(&e)));
        if switched.is_err() {
            ledger.put_back(&before);
            if new {
                let _ = fs::remove_dir_all(&dest);
            }
        }
        switched
    }
}

#[cfg(all(test, unix))]
#[path = "switch_cancel_tests.rs"]
mod cancel_tests;
