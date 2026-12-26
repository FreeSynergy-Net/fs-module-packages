//! The flags of `dnf`, ONE reviewed list as data.
//!
//! Pattern: Specification (a fixed list) - every word that reaches `dnf` as a flag is named here and nowhere else; the marker `--` is
//! no flag but `Argument::EndOfOptions`. A run is built from [`INSTALL`] or [`REMOVE`] only; a test lists [`REVIEWED`], so an added
//! flag fails it. Written with AI help (Claude Sonnet 5.5).

use fs_module_packages_system::{Argument, RepoId};

/// What makes `-y` unable to import a key (measured 2026-12-21, dnf5 5.4.10, root, packages signed by a key unknown to the rpm db):
/// with the default `-y` imports the key a repository names in `gpgkey` and installs; with an empty `gpgkey` list for every repository
/// the run fails with "Signature verification failed" and the key list stays as it was. `-y` then only confirms the transaction.
/// Every package, a local file and every dependency, must verify against a key the rpm db already trusts.
pub(crate) const KEY_GUARDS: [&str; 3] = [
    "--setopt=*.gpgkey=",
    "--setopt=*.gpgcheck=1",
    "--setopt=localpkg_gpgcheck=1",
];

/// The words before the files of an install. A local rpm needs no fresh repository metadata (measured 2026-11-08: a refresh of all
/// repositories is what makes `dnf install` slow); weak dependencies are never taken. The three key guards stand in the middle.
pub(crate) const INSTALL: [&str; 7] = [
    "install",
    "-y",
    "--setopt=metadata_expire=never",
    KEY_GUARDS[0],
    KEY_GUARDS[1],
    KEY_GUARDS[2],
    "--setopt=install_weak_deps=False",
];

/// The words before the package of a removal.
pub(crate) const REMOVE: [&str; 2] = ["remove", "-y"];

/// Every flag word of this kind, the reviewed list (a test holds it exactly).
#[cfg(all(test, unix))]
pub(crate) const REVIEWED: [&str; 8] = [
    "install",
    "-y",
    "--setopt=metadata_expire=never",
    "--setopt=*.gpgkey=",
    "--setopt=*.gpgcheck=1",
    "--setopt=localpkg_gpgcheck=1",
    "--setopt=install_weak_deps=False",
    "remove",
];

/// The flags of `words`, one `--disablerepo` per id of `off` in list order, then the end-of-options marker: every package or file
/// after it is read as a positional.
pub(crate) fn before_positionals(words: &[&'static str], off: &[RepoId]) -> Vec<Argument> {
    let mut arguments: Vec<Argument> = words.iter().copied().map(Argument::Flag).collect();
    arguments.extend(off.iter().cloned().map(Argument::DisableRepo));
    arguments.push(Argument::EndOfOptions);
    arguments
}
