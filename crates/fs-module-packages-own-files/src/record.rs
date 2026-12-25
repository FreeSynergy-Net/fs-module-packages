//! Pattern: Facade over the store's own list of files (`ManifestStore`): write it at install, and make a missing list from the
//! tree that is there (migration). The list is the truth for "what we installed"; `rpm -qf` and `dpkg -S` are only an additional
//! cross-check for files of system packages (the objects of those formats), never required.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::files_list::{collect, package_dir};
use crate::manifest::{Basis, Manifest, ManifestStore};

const SCHEMA: u32 = 1;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn make(
    root: &Path,
    name: &str,
    version: &str,
    source: &str,
    signer: &str,
    basis: Basis,
) -> Result<Manifest, String> {
    let files = collect(&package_dir(root, name, version))
        .map_err(|e| format!("{name}: files not listed: {e}"))?;
    Ok(Manifest {
        schema: SCHEMA,
        name: name.to_owned(),
        version: version.to_owned(),
        source: source.to_owned(),
        signer: signer.to_owned(),
        basis,
        recorded_at: now(),
        files,
    })
}

/// Writes the list of the files the store just unpacked for `name` `version`. A package that has no unpacked directory
/// (rpm, deb: the package manager owns the files) gets no list and the answer is `Ok(false)`.
///
/// # Errors
/// A sentence when the files cannot be read or the list cannot be written.
pub fn record_install(
    root: &Path,
    name: &str,
    version: &str,
    source: &str,
    signer: &str,
) -> Result<bool, String> {
    if !package_dir(root, name, version).is_dir() {
        return Ok(false);
    }
    let manifest = make(root, name, version, source, signer, Basis::Installed)?;
    ManifestStore::new(root)
        .save(&manifest)
        .map_err(|e| format!("{name}: the list of files was not saved: {e:?}"))?;
    Ok(true)
}

fn current_versions(root: &Path) -> Vec<(String, String)> {
    let Ok(dir) = fs::read_dir(root.join("current")) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            let target = fs::read_link(e.path()).ok()?;
            let version = target.file_name()?.to_str()?.to_owned();
            (!name.starts_with('.')).then_some((name, version))
        })
        .collect();
    out.sort();
    out
}

/// Makes the list of every installed package that has none (an installation older than the list), from the tree on disk,
/// marked `Retroactive`. Returns the names made.
///
/// # Errors
/// A sentence for the first package that could not be listed.
pub fn adopt_missing(
    root: &Path,
    source_of: &dyn Fn(&str) -> String,
) -> Result<Vec<String>, String> {
    let store = ManifestStore::new(root);
    let mut made = Vec::new();
    for (name, version) in current_versions(root) {
        let known = store.load(&name).map_err(|e| format!("{name}: {e:?}"))?;
        if known.is_some_and(|m| m.version == version) {
            continue;
        }
        let manifest = make(
            root,
            &name,
            &version,
            &source_of(&name),
            "",
            Basis::Retroactive,
        )?;
        store
            .save(&manifest)
            .map_err(|e| format!("{name}: {e:?}"))?;
        made.push(name);
    }
    Ok(made)
}
