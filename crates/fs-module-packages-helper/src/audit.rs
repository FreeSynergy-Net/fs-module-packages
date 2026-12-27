//! The audit file of the helper.
//!
//! Pattern: Adapter (Audit over one append-only file) - `/var/log/fs-install-helper.log`, mode 0600, root, opened for append without
//! following a link. A line that cannot be written is dropped: the run never changes its answer because of the log.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::PathBuf;

use crate::Audit;

/// The place of the audit file.
pub const AUDIT_FILE: &str = "/var/log/fs-install-helper.log";

/// The audit port over a file.
#[derive(Clone, Debug)]
pub struct LogFile {
    path: PathBuf,
}

impl LogFile {
    /// The log at `path`.
    #[must_use]
    pub const fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The log at its place.
    #[must_use]
    pub fn standard() -> Self {
        Self::at(PathBuf::from(AUDIT_FILE))
    }
}

impl Audit for LogFile {
    fn note(&self, line: &str) {
        let opened = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .custom_flags(i32::try_from(rustix::fs::OFlags::NOFOLLOW.bits()).unwrap_or(0))
            .open(&self.path);
        if let Ok(mut file) = opened {
            let clean: String = line.chars().filter(|c| !c.is_control()).collect();
            let _ = writeln!(file, "{clean}");
        }
    }
}
