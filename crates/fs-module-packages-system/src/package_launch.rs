//! Pattern: Value Object - the program a package ships to be started ([`Launch`]): the resolved absolute path of ONE executable, nothing
//! else. No arguments and no environment: what a caller says is never part of it.

use std::path::{Path, PathBuf};

use crate::windows_name::parts_are_plain;

/// The executable the system found among the files of an installed package. Only an absolute path makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch(PathBuf);

impl Launch {
    /// The launch of `path`; `None` unless it is absolute and has no `.`, `..` or empty part and no control character.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        let text = path.to_str()?;
        // `Path::components` drops a `.` in the middle, so the text itself is split at the separators of the platform (`/` on Unix,
        // `/` and `\` on Windows): no `.`, `..` or empty part. A leading separator is the root, not an empty part.
        let mut parts = text.split(std::path::is_separator);
        if text.starts_with(std::path::is_separator) {
            parts.next();
        }
        let parts: Vec<&str> = parts.collect();
        let plain = path.is_absolute()
            && !text.chars().any(char::is_control)
            && parts.iter().all(|part| !part.is_empty() && *part != "." && *part != "..")
            // what Windows does to a part before it looks at it (trailing dot or space, `:`, device names); nothing of it on Unix
            && (!cfg!(windows) || parts_are_plain(parts.iter().copied()));
        plain.then(|| Self(path.to_owned()))
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// What this answers to `package.launchable`: `launch <path>`; nothing found answers [`Launch::NONE`].
    #[must_use]
    pub fn reply(&self) -> String {
        format!("launch {}", self.0.display())
    }

    /// The answer when the package has nothing to start (or the system cannot say).
    pub const NONE: &'static str = "none";
}
