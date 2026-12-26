//! A pretended package system with a few installed names, that overrides nothing it does not have to.
//!
//! Pattern: Test Double (fake) - a [`PackageSystem`] over a map of installed names; it prepares and removes nothing, and leaves every
//! other answer to the fail-closed defaults of the trait (the premise of [`check_switching_defaults`](super::check_switching_defaults)).
//! Ported from the fake package system of fs-kernel-os 0.10.0 (only what the ported rows use). Written with AI help (Claude Opus 5.5).
use std::collections::BTreeMap;

use crate::{
    OsRefusal, PackageName, PackageSystem, PackageSystemName, Prepared, Presence, RootRun,
};

/// A [`PackageSystem`] named `name` over a map of installed names and their versions.
pub struct FakePackageSystem {
    name: PackageSystemName,
    installed: BTreeMap<String, String>,
}

impl FakePackageSystem {
    /// A system `name` that has `installed` (name, version).
    #[must_use]
    pub fn new(name: PackageSystemName, installed: &[(&str, &str)]) -> Self {
        Self {
            name,
            installed: installed
                .iter()
                .map(|(package, version)| ((*package).to_owned(), (*version).to_owned()))
                .collect(),
        }
    }
}

impl PackageSystem for FakePackageSystem {
    fn name(&self) -> &PackageSystemName {
        &self.name
    }

    fn state(&self, name: &PackageName) -> Result<Presence, OsRefusal> {
        Ok(self
            .installed
            .get(name.as_str())
            .map_or(Presence::Absent, |version| Presence::present(version)))
    }

    fn prepare<'a>(
        &'a self,
        _name: &PackageName,
        _bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, OsRefusal> {
        Err(OsRefusal::forbidden("the fake prepares nothing"))
    }

    fn remove(&self, _name: &PackageName, _root: RootRun<'_>) -> Result<(), OsRefusal> {
        Err(OsRefusal::forbidden("the fake removes nothing"))
    }
}
