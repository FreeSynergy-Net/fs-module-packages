//! The audit file of the helper.
//!
//! Pattern: Adapter (Audit over one append-only file) - `/var/log/fs-install-helper.log`, mode 0600, root, opened for append without
//! following a link. A line that cannot be written is dropped: the run never changes its answer because of the log.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::PathBuf;

use crate::Audit;

/// The place of the audit file.
pub const AUDIT_FILE: &str = "/var/log/fs-install-helper.log";

/// The audit port over a file.
#[derive(Clone, Debug)]
pub struct LogFile {
    path: PathBuf,
    guarded: bool,
}

impl LogFile {
    /// The log at `path`.
    #[must_use]
    pub const fn at(path: PathBuf) -> Self {
        Self {
            path,
            guarded: false,
        }
    }

    /// The log at `path`, written only while the folder it lies in is owned by root and closed to group and others for writing (the
    /// guard of the real place: a folder others can write to could swap the file for a link).
    #[must_use]
    pub const fn guarded(path: PathBuf) -> Self {
        Self {
            path,
            guarded: true,
        }
    }

    /// The log at its place, guarded.
    #[must_use]
    pub fn standard() -> Self {
        Self::guarded(PathBuf::from(AUDIT_FILE))
    }

    fn folder_is_safe(&self) -> bool {
        self.path
            .parent()
            .and_then(|folder| std::fs::metadata(folder).ok())
            .is_some_and(|facts| facts.uid() == 0 && facts.mode() & 0o022 == 0)
    }
}

impl Audit for LogFile {
    fn note(&self, line: &str) {
        if self.guarded && !self.folder_is_safe() {
            return;
        }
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
