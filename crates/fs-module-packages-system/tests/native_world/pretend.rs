//! Pattern: Test double - the pretended package system of `native_world`: a file that waits, the run of several files, and the
//! `PackageSystem` over the shared `World`.

use std::ffi::OsStr;
use std::sync::{Arc, Mutex};

use fs_kernel_types::contract_name::CheckedName as _;
use fs_module_packages_system::{
    OsRefusal, PackageName, PackageSystem, PackageSystemName, Prepared, Presence, RootRun,
    Together, Version,
};

use super::World;

#[derive(Clone)]
pub struct Pretend(pub Arc<Mutex<World>>);

pub struct File<'a> {
    pub of: &'a Pretend,
    pub text: String,
}

impl Drop for File<'_> {
    fn drop(&mut self) {
        let mut world = self.of.0.lock().unwrap();
        if !world.leaky {
            world.waiting -= 1;
        }
    }
}

impl Prepared for File<'_> {
    fn holds(&self) -> Result<(PackageName, Option<Version>), OsRefusal> {
        let (n, v) = self
            .text
            .split_once('|')
            .ok_or_else(|| OsRefusal::failed("unreadable"))?;
        let n = PackageName::new(n).ok_or_else(|| OsRefusal::failed("unreadable"))?;
        Ok((n, Version::parse(v)))
    }

    fn install(&self, _root: RootRun<'_>) -> Result<(), OsRefusal> {
        let (n, v) = self.holds()?;
        let mut world = self.of.0.lock().unwrap();
        world.installs += 1;
        world.switch(n.as_str(), v)
    }

    fn operand(&self) -> Option<&OsStr> {
        Some(OsStr::new(&self.text))
    }
}

impl Together for Pretend {
    fn install(&self, files: &[&OsStr], _root: RootRun<'_>) -> Result<(), OsRefusal> {
        let mut world = self.0.lock().unwrap();
        world.together_runs += 1;
        for file in files {
            let text = file.to_str().unwrap_or_default();
            let (n, v) = text.split_once('|').unwrap_or_default();
            world.switch(n, Version::parse(v))?;
        }
        Ok(())
    }
}

impl PackageSystem for Pretend {
    fn name(&self) -> &PackageSystemName {
        static NAME: std::sync::OnceLock<PackageSystemName> = std::sync::OnceLock::new();
        NAME.get_or_init(|| PackageSystemName::parse("pretend").unwrap())
    }

    fn state(&self, name: &PackageName) -> Result<Presence, OsRefusal> {
        let world = self.0.lock().unwrap();
        if world.mute {
            return Err(OsRefusal::failed("mute"));
        }
        Ok(world
            .installed
            .get(name.as_str())
            .map_or(Presence::Absent, |v| Presence::present(&v.to_string())))
    }

    fn prepare<'a>(
        &'a self,
        _name: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, OsRefusal> {
        self.0.lock().unwrap().waiting += 1;
        Ok(Box::new(File {
            of: self,
            text: String::from_utf8_lossy(bytes).into_owned(),
        }))
    }

    fn remove(&self, name: &PackageName, _root: RootRun<'_>) -> Result<(), OsRefusal> {
        let mut world = self.0.lock().unwrap();
        world.removes += 1;
        if std::mem::take(&mut world.fail) {
            return Err(OsRefusal::failed("boom"));
        }
        world.installed.remove(name.as_str());
        Ok(())
    }

    fn kept(&self, _name: &PackageName) -> Result<Vec<Version>, OsRefusal> {
        Ok(self.0.lock().unwrap().kept.clone())
    }

    fn downgrade(
        &self,
        name: &PackageName,
        to: &Version,
        _root: RootRun<'_>,
    ) -> Result<(), OsRefusal> {
        let mut world = self.0.lock().unwrap();
        world.downgrades += 1;
        world.installed.insert(name.as_str().to_owned(), *to);
        Ok(())
    }

    fn together(&self) -> Option<&dyn Together> {
        self.0
            .lock()
            .unwrap()
            .at_once
            .then_some(self as &dyn Together)
    }
}
