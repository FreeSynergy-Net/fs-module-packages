//! A pretended system install with a verified declaration and a package folder that says more.
//!
//! Pattern: Test Double (fake) - [`FakeSystem`] installs and removes owners in a set and gives the programs of the VERIFIED
//! declaration; [`FolderSystem`] is the mutant that gives the programs of the package folder instead.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use fs_core_value::ProgramName;

use super::log::{Event, Log};
use crate::{Owner, ProgramsCall, SystemFault, SystemInstall};

/// The pretended system.
#[derive(Debug, Default)]
pub struct FakeSystem {
    declared: Mutex<BTreeMap<String, Vec<ProgramName>>>,
    folder: Mutex<BTreeMap<String, Vec<ProgramName>>>,
    files: Mutex<BTreeSet<String>>,
    log: Log,
}

impl FakeSystem {
    /// A system that writes to `log`.
    #[must_use]
    pub fn new(log: Log) -> Self {
        Self {
            log,
            ..Self::default()
        }
    }

    /// `owner` declares `programs` (verified); its package folder carries `folder`.
    ///
    /// # Panics
    /// When a row poisoned the system.
    pub fn offer(&self, owner: &Owner, programs: Vec<ProgramName>, folder: Vec<ProgramName>) {
        let key = owner.to_string();
        self.declared
            .lock()
            .expect("system")
            .insert(key.clone(), programs);
        self.folder.lock().expect("system").insert(key, folder);
    }

    /// The files of `owner` are on the system.
    ///
    /// # Panics
    /// When a row poisoned the system.
    #[must_use]
    pub fn has_files(&self, owner: &Owner) -> bool {
        self.files
            .lock()
            .expect("system")
            .contains(&owner.to_string())
    }

    fn install_from(
        &self,
        owner: &Owner,
        from: &Mutex<BTreeMap<String, Vec<ProgramName>>>,
    ) -> Result<Option<ProgramsCall>, SystemFault> {
        let key = owner.to_string();
        let programs = from.lock().expect("system").get(&key).cloned();
        let Some(programs) = programs else {
            return Err(SystemFault(format!("no package {key}")));
        };
        self.files.lock().expect("system").insert(key.clone());
        self.log.push(Event::FilesInstalled(key));
        if programs.is_empty() {
            return Ok(None);
        }
        ProgramsCall::new(owner.clone(), programs)
            .map(Some)
            .map_err(|refusal| SystemFault(format!("{refusal:?}")))
    }
}

impl SystemInstall for FakeSystem {
    fn install(&self, owner: &Owner) -> Result<Option<ProgramsCall>, SystemFault> {
        self.install_from(owner, &self.declared)
    }

    fn remove(&self, owner: &Owner) -> Result<(), SystemFault> {
        let key = owner.to_string();
        self.files.lock().expect("system").remove(&key);
        self.log.push(Event::FilesRemoved(key));
        Ok(())
    }
}

/// MUTANT: the programs of the package folder, not of the verified declaration.
pub struct FolderSystem<'a>(pub &'a FakeSystem);

impl SystemInstall for FolderSystem<'_> {
    fn install(&self, owner: &Owner) -> Result<Option<ProgramsCall>, SystemFault> {
        self.0.install_from(owner, &self.0.folder)
    }

    fn remove(&self, owner: &Owner) -> Result<(), SystemFault> {
        self.0.remove(owner)
    }
}
