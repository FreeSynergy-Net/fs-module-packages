//! Pattern: Adapter – the installed layout of a program (format 3) read for the installed record: one bounded read of the file at the
//! fixed relative path below the program's folder, parsed by the one reader of the format (`fs-format-layout`), checked against the
//! package that was installed, and kept as a [`LayoutFact`]: either what the layout says plus the SHA-256 of the file, or one closed word.
//!
//! # Guarantees
//! 1. The file is found at `<folder>/packaging/layout/<package>-layout.toml` only; no link is followed (a link in the path, the
//!    folder itself included, is `layout-refused`), only a regular file is read, at most [`TEXT_MOST`] bytes plus one.
//! 2. The reader is the format's own: nothing of the layout text is repaired or guessed here.
//! 3. A layout whose program or version is not the package's is `layout-mismatch`; a missing file is `layout-missing`; any other
//!    fault is `layout-refused`. A word leaves the record without a host (the start refuses such a record): the files stay.
//! 4. The host is never resolved or started here.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use fs_core_value::CheckedName as _;
use fs_format_layout::{TEXT_MOST, parse_layout};
use sha2::{Digest as _, Sha256};

/// What the installer keeps of the installed layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutFact {
    /// The layout was read and is the package's.
    Read {
        /// The host: the plain binary name the program starts with.
        host: String,
        /// The module needs, one `<module> <range>` per entry, joined by `;`; [`NEEDS_NOT_DECLARED`] when the layout names no module.
        modules: String,
        /// The SHA-256 of the layout file as it was read, lower-case hex.
        sha256: String,
    },
    /// No layout facts: the closed word (`layout-refused`, `layout-missing`, `layout-mismatch`).
    Word(&'static str),
}

/// The word of a layout that is not a regular file below the folder, or does not read.
pub const REFUSED: &str = "layout-refused";
/// The word of a layout that is not there.
pub const MISSING: &str = "layout-missing";
/// The word of a layout of another program or version than the package's.
pub const MISMATCH: &str = "layout-mismatch";

/// What the record says of the module needs of a layout that declares none.
pub const NEEDS_NOT_DECLARED: &str = "needs not declared";

/// The relative place of the layout of `package` below its folder.
#[must_use]
pub fn relative_path(package: &str) -> String {
    format!("packaging/layout/{package}-layout.toml")
}

/// Reads the layout of `package` at `version` below `folder`.
#[must_use]
pub fn read_installed(folder: &Path, package: &str, version: &str) -> LayoutFact {
    let Some(bytes) = read_file(folder, &relative_path(package)) else {
        return LayoutFact::Word(if exists(folder, package) {
            REFUSED
        } else {
            MISSING
        });
    };
    let Ok(text) = String::from_utf8(bytes.clone()) else {
        return LayoutFact::Word(REFUSED);
    };
    let Ok(layout) = parse_layout(&text) else {
        return LayoutFact::Word(REFUSED);
    };
    if layout.program().as_str() != package.strip_prefix("fs-").unwrap_or(package)
        || layout.version().to_string() != version
    {
        return LayoutFact::Word(MISMATCH);
    }
    let modules = layout
        .modules()
        .iter()
        .map(|need| format!("{} {}", need.name.as_str(), need.requires))
        .collect::<Vec<_>>()
        .join(";");
    // a layout without a module says nothing about needs: the record says so in words, never an empty list that reads as "needs nothing"
    let modules = if modules.is_empty() {
        NEEDS_NOT_DECLARED.to_owned()
    } else {
        modules
    };
    LayoutFact::Read {
        host: layout.host().to_owned(),
        modules,
        sha256: hex(&Sha256::digest(&bytes)),
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Whether anything lies at the layout's place (a link, a folder, a file): the difference between missing and refused.
fn exists(folder: &Path, package: &str) -> bool {
    std::fs::symlink_metadata(folder.join(relative_path(package))).is_ok()
}

/// The bytes of the regular file at `relative` below `folder`, no link followed (the folder and every part of the path are checked
/// with `symlink_metadata`), at most `TEXT_MOST` bytes (more is `None`).
fn read_file(folder: &Path, relative: &str) -> Option<Vec<u8>> {
    let mut at = folder.to_path_buf();
    if std::fs::symlink_metadata(&at)
        .ok()?
        .file_type()
        .is_symlink()
    {
        return None;
    }
    for part in relative.split('/') {
        at.push(part);
        let kind = std::fs::symlink_metadata(&at).ok()?.file_type();
        if kind.is_symlink() {
            return None;
        }
    }
    if !std::fs::symlink_metadata(&at).ok()?.file_type().is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(&at)
        .ok()?
        .take(u64::try_from(TEXT_MOST).ok()? + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= TEXT_MOST).then_some(bytes)
}
