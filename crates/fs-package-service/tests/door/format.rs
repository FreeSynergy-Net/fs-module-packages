//! Pattern: Test double - the package format of the pretended system, one file at a time or several in one run.

use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_signing::{Digest, Stage as _};
use fs_lib_package_command::{Origin, Prepared, State, SystemFormat, Together};

use super::World;

pub struct Format(pub World);

struct File(World, String);

impl Prepared for File {
    fn holds(&self) -> Result<(String, Option<Version>), Refusal> {
        let (name, version) = self.1.split_once('|').unwrap();
        Ok((name.to_owned(), Version::parse(version)))
    }

    fn install(&self) -> Result<(), Refusal> {
        let (name, version) = self.1.split_once('|').unwrap();
        let mut state = self.0.get();
        state.waited_during_run = state
            .shelf
            .as_ref()
            .map(|shelf| shelf.staged(&Digest::of(self.1.as_bytes())).is_some());
        state.installed.insert(name.into(), version.into());
        state.changes.push(format!("install {name} {version}"));
        state.runs.push(vec![name.to_owned()]);
        Ok(())
    }

    fn operand(&self) -> Option<&std::ffi::OsStr> {
        Some(std::ffi::OsStr::new(&self.1))
    }
}

impl Together for Format {
    fn install(&self, files: &[&std::ffi::OsStr]) -> Result<(), Refusal> {
        let mut state = self.0.get();
        let mut run = Vec::new();
        for file in files {
            let (name, version) = file.to_str().unwrap().split_once('|').unwrap();
            state.installed.insert(name.into(), version.into());
            state.changes.push(format!("install {name} {version}"));
            run.push(name.to_owned());
        }
        state.runs.push(run);
        Ok(())
    }
}

impl SystemFormat for Format {
    fn together(&self) -> Option<&dyn Together> {
        Some(self)
    }

    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        let facts = self.0.get();
        if facts.unknown {
            return Err(Refusal::from_wire("internal", 500, "cannot be asked", None));
        }
        Ok(facts
            .installed
            .get(name.as_str())
            .map_or(State::Absent, |v| State::Present(Version::parse(v))))
    }

    fn prepare<'a>(
        &'a self,
        _: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, Refusal> {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        Ok(Box::new(File(self.0.clone(), text)))
    }

    fn origin(&self, _: &PackageName) -> Result<Origin, Refusal> {
        Ok(Origin::from_reply(self.0.get().origin))
    }

    fn remove(&self, name: &PackageName) -> Result<(), Refusal> {
        let mut state = self.0.get();
        state.installed.remove(name.as_str());
        state.changes.push(format!("remove {}", name.as_str()));
        Ok(())
    }
}
