//! Pattern: Specification over the list - what each listed file is now (`Verdict`), the check of one package (`Report`) and the
//! check of all of ours (`verify`). A package without a list gets one first, marked as made afterwards.
//! Written with AI help (Claude Sonnet 5.5).

use std::path::Path;

use crate::files_list::{package_dir, within};
use crate::manifest::{Manifest, ManifestStore};
use crate::own_judge::{judge, stray};
use crate::record::adopt_missing;

/// What a file is now, against the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Same checksum.
    Intact,
    /// Another checksum: the file was changed after the install.
    Changed,
    /// The file is gone.
    Missing,
    /// The content is the same but the permission bits are not (or a setuid, setgid or sticky bit is set).
    Mode,
    /// It is no longer a regular file (a link, a folder).
    Type,
    /// It is there but cannot be read.
    Unreadable,
}

/// The check of one package.
#[derive(Debug)]
pub struct Report {
    /// The list that was checked.
    pub manifest: Manifest,
    /// Each file with its verdict, in the order of the list.
    pub files: Vec<(String, Verdict)>,
    /// The list was made just now from the tree (migration): changes before now cannot be seen.
    pub made_now: bool,
    /// Files in the package folder that are not in the list (strangers: added after the install). Not an error, a warning.
    pub extra: Vec<String>,
}

impl Report {
    /// Every listed file is as it was: same content, same mode, a regular file, readable. Strangers (`extra`) do not count here.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.files.iter().all(|(_, v)| *v == Verdict::Intact)
    }
}

fn check(root: &Path, manifest: &Manifest) -> Vec<(String, Verdict)> {
    let dir = package_dir(root, &manifest.name, &manifest.version);
    manifest
        .files
        .iter()
        .map(|f| {
            // a path of the list that leaves the folder is never read
            let verdict = within(&dir, &f.path).map_or(Verdict::Unreadable, |path| judge(&path, f));
            (f.path.clone(), verdict)
        })
        .collect()
}

/// Checks our own installations against their lists (`only` = one package). A package without a list gets one first,
/// marked as made afterwards. Only what the store installed is checked.
///
/// # Errors
/// A sentence when a list cannot be read or made.
pub fn verify(
    root: &Path,
    only: Option<&str>,
    source_of: &dyn Fn(&str) -> String,
) -> Result<Vec<Report>, String> {
    let made = adopt_missing(root, source_of)?;
    let store = ManifestStore::new(root);
    let mut reports = Vec::new();
    for name in store.names().map_err(|e| format!("{e:?}"))? {
        if only.is_some_and(|o| o != name) {
            continue;
        }
        let Some(manifest) = store.load(&name).map_err(|e| format!("{name}: {e:?}"))? else {
            continue;
        };
        let dir = package_dir(root, &manifest.name, &manifest.version);
        reports.push(Report {
            files: check(root, &manifest),
            made_now: made.contains(&name),
            extra: stray(&dir, &manifest.files).unwrap_or_default(),
            manifest,
        });
    }
    if let Some(o) = only.filter(|_| reports.is_empty()) {
        return Err(format!("{o} is not installed by this store"));
    }
    Ok(reports)
}
