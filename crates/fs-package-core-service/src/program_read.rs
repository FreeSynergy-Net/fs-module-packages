//! Pattern: Adapter – the installed program file of a program read for the installed record: one bounded read of the file at the fixed
//! relative place below the program's folder, parsed by the one reader of the format (`fs-format-fsp`, role `program`), checked against
//! the package that was installed, and kept as a [`ProgramFact`]: either what the file says plus the SHA-256 of the file, or one closed word.
//!
//! # Guarantees
//! 1. The file is found at `programs/<name>/program.toml` below the folder only; no link is followed (a link in the path, the folder
//!    itself included, is `program-refused`), only a regular file is read, at most [`MAX_PROGRAM_TEXT`] bytes plus one.
//! 2. The reader is the format's own: nothing of the program text is repaired or guessed here.
//! 3. A file whose name or version is not the package's is `program-mismatch`; a missing file is `program-missing`; any other fault is
//!    `program-refused`. A word leaves the record without program facts (the start refuses such a record): the files stay.
//! 4. No program is resolved or started here.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use fs_core_value::CheckedName as _;
use fs_format_fsp::{MAX_PROGRAM_TEXT, parse_program};
use sha2::{Digest as _, Sha256};

/// What the installer keeps of the installed program file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramFact {
    /// The file was read and is the package's.
    Read {
        /// The frontends, one `<frontend>[ host=<binary name>][ (start)]` per entry (the one it opens in without a choice marked), joined by `;`.
        frontends: String,
        /// The module needs, one `<module> <range>` per entry, joined by `;`; [`NEEDS_NOT_DECLARED`] when the file names no module.
        modules: String,
        /// The SHA-256 of the file as it was read, lower-case hex.
        sha256: String,
    },
    /// No program facts: the closed word (`program-refused`, `program-missing`, `program-mismatch`).
    Word(&'static str),
}

/// The word of a program file that is not a regular file below the folder, or does not read.
pub const REFUSED: &str = "program-refused";
/// The word of a program file that is not there.
pub const MISSING: &str = "program-missing";
/// The word of a program file of another program or version than the package's.
pub const MISMATCH: &str = "program-mismatch";

/// What the record says of the module needs of a program that declares none.
pub const NEEDS_NOT_DECLARED: &str = "needs not declared";

/// The program name of a package: the package name without the `fs-` prefix.
fn program_name(package: &str) -> &str {
    package.strip_prefix("fs-").unwrap_or(package)
}

/// The relative place of the program file of `package` below its folder.
#[must_use]
pub fn relative_path(package: &str) -> String {
    format!("programs/{}/program.toml", program_name(package))
}

/// Reads the program file of `package` at `version` below `folder`.
#[must_use]
pub fn read_installed(folder: &Path, package: &str, version: &str) -> ProgramFact {
    let Some(bytes) = read_file(folder, &relative_path(package)) else {
        return ProgramFact::Word(if exists(folder, package) {
            REFUSED
        } else {
            MISSING
        });
    };
    let Ok(text) = String::from_utf8(bytes.clone()) else {
        return ProgramFact::Word(REFUSED);
    };
    let Ok(file) = parse_program(&text) else {
        return ProgramFact::Word(REFUSED);
    };
    if file.name().as_str() != program_name(package) || file.version().to_string() != version {
        return ProgramFact::Word(MISMATCH);
    }
    let modules = file
        .modules()
        .iter()
        .map(|need| format!("{} {}", need.name.as_str(), need.requires))
        .collect::<Vec<_>>()
        .join(";");
    // a program without a module says nothing about needs: the record says so in words, never an empty list that reads as "needs nothing"
    let modules = if modules.is_empty() {
        NEEDS_NOT_DECLARED.to_owned()
    } else {
        modules
    };
    let frontends = file
        .frontends()
        .iter()
        .map(|frontend| {
            let mut entry = frontend.name.to_string();
            if let Some(host) = &frontend.host {
                entry.push_str(&format!(" host={}", host.as_str()));
            }
            if frontend.start {
                entry.push_str(" (start)");
            }
            entry
        })
        .collect::<Vec<_>>()
        .join(";");
    ProgramFact::Read {
        frontends,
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

/// Whether anything lies at the program file's place (a link, a folder, a file): the difference between missing and refused.
fn exists(folder: &Path, package: &str) -> bool {
    std::fs::symlink_metadata(folder.join(relative_path(package))).is_ok()
}

/// The bytes of the regular file at `relative` below `folder`, no link followed (the folder and every part of the path are checked
/// with `symlink_metadata`), at most `MAX_PROGRAM_TEXT` bytes (more is `None`).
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
        .take(u64::try_from(MAX_PROGRAM_TEXT).ok()? + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_PROGRAM_TEXT).then_some(bytes)
}
