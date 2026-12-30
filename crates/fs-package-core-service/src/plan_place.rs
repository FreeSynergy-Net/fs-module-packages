//! Pattern: Guard – the private place of the plans of the person: `<runtime dir>/freesynergy/install-plans/`, a folder of mode 0700 below
//! trusted folders, and files created new (never overwritten, never through a link) with mode 0600, all as the user of this process.
//! The plan is written LAST, so a plan file never exists without the staged file of every member and its signature.

use std::fs::{DirBuilder, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use crate::plan_files::{NotWritten, PlanFiles, PlanSet};
use crate::trusted_file::trusted_folder;

/// The folders below the runtime directory.
const BELOW: [&str; 2] = ["freesynergy", "install-plans"];

/// The private place of the plans.
#[derive(Clone, Debug)]
pub struct PlanPlace {
    folder: PathBuf,
}

impl PlanPlace {
    /// The place below `runtime_dir` (the runtime directory of the user id), made 0700 where it is missing and judged as trusted.
    ///
    /// # Errors
    /// [`NotWritten`]: `folder-untrusted`, `folder-not-made`, `folder-not-private`.
    pub fn below(runtime_dir: &Path) -> Result<Self, NotWritten> {
        let no = |code| NotWritten { code };
        trusted_folder(runtime_dir).map_err(|_| no("folder-untrusted"))?;
        let folder: PathBuf = BELOW
            .iter()
            .fold(runtime_dir.to_path_buf(), |p, n| p.join(n));
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)
            .map_err(|_| no("folder-not-made"))?;
        trusted_folder(&folder).map_err(|_| no("folder-untrusted"))?;
        let meta = std::fs::metadata(&folder).map_err(|_| no("folder-not-made"))?;
        if meta.mode() & 0o777 != 0o700 || meta.uid() != rustix::process::geteuid().as_raw() {
            return Err(no("folder-not-private"));
        }
        Ok(Self { folder })
    }

    /// The folder of the plans.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn create(&self, name: &str, bytes: &[u8], made: &mut Vec<PathBuf>) -> Result<(), NotWritten> {
        let path = self.folder.join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(i32::try_from(rustix::fs::OFlags::NOFOLLOW.bits()).unwrap_or(0))
            .open(&path)
            .map_err(|why| NotWritten {
                code: if why.kind() == std::io::ErrorKind::AlreadyExists {
                    "file-exists"
                } else {
                    "file-not-written"
                },
            })?;
        made.push(path);
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| NotWritten {
                code: "file-not-written",
            })
    }
}

impl PlanFiles for PlanPlace {
    fn put(&self, set: &PlanSet<'_>) -> Result<(), NotWritten> {
        let mut made = Vec::new();
        let result = set
            .staged
            .iter()
            .try_for_each(|file| self.create(file.name, file.bytes, &mut made))
            .and_then(|()| self.create(&format!("{}.sig", set.id_hex), set.signature, &mut made))
            .and_then(|()| self.create(&format!("{}.toml", set.id_hex), set.plan, &mut made));
        if result.is_err() {
            // only what THIS call made (create-new proves it is ours) is removed
            for path in made {
                let _ = std::fs::remove_file(path);
            }
        }
        result
    }
}
