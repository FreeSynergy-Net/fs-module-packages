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
//! 4. The header of each frontend file the program file names (only those paths, below the program's folder, read the same way) is read
//!    by the reader of the frontend format (`fs-format-fsf`): a missing file is `frontend-missing`, any other fault, or a header of another
//!    frontend than the one named, or an engine that is not an engine NAME (lower-case words, single dashes, at most 32 characters),
//!    is `frontend-refused`; either leaves the record without program facts.
//! 5. No program is resolved or started here.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use fs_core_value::CheckedName as _;
use fs_format_fsf::{BODY_MOST, HEADER_MOST, parse_frontend};
use fs_format_fsp::{MAX_PROGRAM_TEXT, parse_program};
use sha2::{Digest as _, Sha256};

/// What the installer keeps of the installed program file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramFact {
    /// The file was read and is the package's.
    Read {
        /// The frontends, one `<frontend>[ engine=<engine>][ (start)]` per entry (the one it opens in without a choice marked; the engine
        /// only when the header of the frontend file names one), joined by `;`.
        frontends: String,
        /// The module needs, one `<module> <range>` per entry, joined by `;`; [`NEEDS_NOT_DECLARED`] when the file names no module.
        modules: String,
        /// The SHA-256 of the file as it was read, lower-case hex.
        sha256: String,
    },
    /// No program facts: the closed word (`program-refused`, `program-missing`, `program-mismatch`, `frontend-refused`,
    /// `frontend-missing`).
    Word(&'static str),
}

/// The word of a program file that is not a regular file below the folder, or does not read.
pub const REFUSED: &str = "program-refused";
/// The word of a program file that is not there.
pub const MISSING: &str = "program-missing";
/// The word of a program file of another program or version than the package's.
pub const MISMATCH: &str = "program-mismatch";

/// The word of a frontend file that is refused (bad header, a link, too long, or another frontend than the one named).
pub const FRONTEND_REFUSED: &str = "frontend-refused";
/// The word of a frontend file the program file names that is not there.
pub const FRONTEND_MISSING: &str = "frontend-missing";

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
    let Some(bytes) = read_file(folder, &relative_path(package), MAX_PROGRAM_TEXT) else {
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
    let mut entries = Vec::new();
    for frontend in file.frontends() {
        let relative = format!(
            "programs/{}/{}",
            program_name(package),
            frontend.description
        );
        let Some(bytes) = read_file(folder, &relative, HEADER_MOST + BODY_MOST) else {
            return ProgramFact::Word(if exists_at(folder, &relative) {
                FRONTEND_REFUSED
            } else {
                FRONTEND_MISSING
            });
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return ProgramFact::Word(FRONTEND_REFUSED);
        };
        let Ok(header) = parse_frontend(&text) else {
            return ProgramFact::Word(FRONTEND_REFUSED);
        };
        if header.name().to_string() != frontend.name.to_string() {
            return ProgramFact::Word(FRONTEND_REFUSED);
        }
        let mut entry = frontend.name.to_string();
        if let Some(engine) = header.engine() {
            if !engine_name(engine) {
                return ProgramFact::Word(FRONTEND_REFUSED);
            }
            entry.push_str(" engine=");
            entry.push_str(engine);
        }
        if frontend.start {
            entry.push_str(" (start)");
        }
        entries.push(entry);
    }
    let frontends = entries.join(";");
    ProgramFact::Read {
        frontends,
        modules,
        sha256: hex(&Sha256::digest(&bytes)),
    }
}

/// Whether `text` is an engine NAME (`blinc`): lower-case words of letters and digits, single dashes between them, at most 32 characters.
/// A binary name or any other shape is refused; the starter builds the window binary from the name by one fixed rule.
fn engine_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 32
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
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
    exists_at(folder, &relative_path(package))
}

fn exists_at(folder: &Path, relative: &str) -> bool {
    std::fs::symlink_metadata(folder.join(relative)).is_ok()
}

/// The bytes of the regular file at `relative` below `folder`, no link followed (the folder and every part of the path are checked
/// with `symlink_metadata`), at most `most` bytes (more is `None`).
fn read_file(folder: &Path, relative: &str, most: usize) -> Option<Vec<u8>> {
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
        .take(u64::try_from(most).ok()? + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= most).then_some(bytes)
}
