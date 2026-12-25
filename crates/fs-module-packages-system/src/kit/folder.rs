//! A fresh folder for one test.
//!
//! Pattern: Test Double (a scratch place). Written with AI help (Claude Sonnet 5.5).
use std::fs;
use std::path::PathBuf;

/// A folder that is removed when it is dropped; `files` is the (not yet made) folder a kind keeps its private files in.
pub struct Bench {
    _tmp: tempfile::TempDir,
    /// The folder for the private files of the kind below the bench; its path is a real path (no links).
    pub files: PathBuf,
}

impl Bench {
    /// Nothing is left in the folder of the private files (a folder that is not there holds nothing).
    #[must_use]
    pub fn clean(&self) -> bool {
        fs::read_dir(&self.files).map_or(true, |entries| entries.count() == 0)
    }
}

/// A bench below the folder of the test binary (inside the build's target folder, never below /tmp), its names starting with `prefix`.
///
/// # Panics
/// When the folder cannot be made: a test cannot go on without it.
#[must_use]
pub fn bench_folder(prefix: &str) -> Bench {
    let exe = std::env::current_exe().expect("the test binary");
    let tmp = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(exe.parent().expect("a folder"))
        .expect("a fresh folder");
    let files = fs::canonicalize(tmp.path())
        .expect("real path")
        .join("files");
    Bench { _tmp: tmp, files }
}
