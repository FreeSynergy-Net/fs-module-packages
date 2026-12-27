//! The plan place of the person, read as the person through the parts of the OS.
//!
//! Pattern: Adapter (PlanStore over `trusted_path` and `file_handle`) - the folder is judged by handle with the floor `Person` (every
//! folder on the way owned by root or by that person, none writable by others), each file is opened by ONE plain name below the judged
//! folder with the file owned by that person and nobody else (`Install::Unpackaged`), and read through the judged handle, bounded.

use std::ffi::OsString;
use std::io::Read as _;
use std::path::PathBuf;

use fs_core_os::{Install, PathFloor, PathTarget, PlanId, this_node};
use fs_core_os::{FileHandlePart as _, OsNode as _, TrustedPathPart as _};
use fs_core_door_signing::MAX_SIGNATURE;
use fs_module_packages_plan::StagedName;

use crate::person::as_person;
use crate::{PlanFiles, PlanStore, StoreRefused};

/// The longest plan file the store reads (the door's bound).
const PLAN_LIMIT: u64 = fs_core_door_signing::MAX_PLAN;

/// The plans of one person: below `folder`, files `<plan-id>.toml` and `<plan-id>.sig`, and the staged files by their names.
#[derive(Clone, Debug)]
pub struct PersonStore {
    uid: u32,
    folder: PathBuf,
}

impl PersonStore {
    /// The store of person `uid` at `folder` (absolute).
    #[must_use]
    pub const fn new(uid: u32, folder: PathBuf) -> Self {
        Self { uid, folder }
    }

    /// The plan place of a person: below the runtime folder of that user id.
    #[must_use]
    pub fn place_of(uid: u32) -> PathBuf {
        PathBuf::from(format!("/run/user/{uid}/freesynergy/install-plans"))
    }

    fn read(&self, name: OsString, limit: u64) -> Result<Vec<u8>, StoreRefused> {
        let folder = self.folder.clone();
        as_person(self.uid, move || {
            let node = this_node();
            let judged = node
                .trusted_path()
                .judge(&folder, &PathFloor::Person, PathTarget::Folder)
                .ok()?;
            let file = node
                .file_handle()
                .open_in(&judged, &name, Install::Unpackaged, PathTarget::File)
                .ok()?;
            let mut open = node.file_handle().reopen_for_read(&file).ok()?;
            let mut bytes = Vec::new();
            (&mut open).take(limit + 1).read_to_end(&mut bytes).ok()?;
            (u64::try_from(bytes.len()).ok()? <= limit).then_some(bytes)
        })
        .flatten()
        .ok_or(StoreRefused)
    }
}

impl PlanStore for PersonStore {
    fn plan_files(&self, id: PlanId) -> Result<PlanFiles, StoreRefused> {
        let hex = id.to_hex();
        let plan = self.read(OsString::from(format!("{hex}.toml")), PLAN_LIMIT)?;
        let signature = self.read(
            OsString::from(format!("{hex}.sig")),
            u64::try_from(MAX_SIGNATURE).unwrap_or(u64::MAX),
        )?;
        Ok(PlanFiles { plan, signature })
    }

    fn staged_file(&self, name: &StagedName, limit: u64) -> Result<Vec<u8>, StoreRefused> {
        self.read(OsString::from(name.as_str()), limit)
    }
}
