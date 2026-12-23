//! Pattern: Test double - what the pretended `rpm` says about files and installed provides. The system provides what
//! is installed; every asking about a file is counted, so a test can say "never asked".

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_signing::Staged;
use fs_os_rpm::{Capability, Provision, Requirement, Requirements};

use super::{Machine, NAME};

fn holds(staged: &Staged) -> (String, String) {
    let text = String::from_utf8(staged.bytes().to_vec()).unwrap();
    let (name, version) = text.split_once('|').unwrap();
    (name.to_owned(), version.to_owned())
}

fn parsed<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<Requirement> {
    lines.into_iter().filter_map(Requirement::parse).collect()
}

impl Requirements for Machine {
    fn of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        let mut state = self.world.get();
        state.asked += 1;
        let (name, _) = holds(staged);
        Ok(if name == NAME {
            parsed(state.needs.iter().copied())
        } else {
            let other = state.others.get(name.as_str());
            parsed(other.into_iter().flat_map(|o| o.needs.iter().copied()))
        })
    }

    fn provides(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        let state = self.world.get();
        let (name, version) = holds(staged);
        let own = format!("{name} = {version}-1");
        let more = if name == NAME {
            state.provides.clone()
        } else {
            let other = state.others.get(name.as_str());
            other.map(|o| o.provides.clone()).unwrap_or_default()
        };
        Ok(parsed(more.into_iter().chain([own.as_str()])))
    }

    fn provided(&self, name: &Capability) -> Result<Provision, Refusal> {
        let state = self.world.get();
        let virtually = parsed(state.provided.iter().copied())
            .iter()
            .any(|p| p.capability() == Some(name));
        Ok(
            if virtually || state.installed.contains_key(name.as_str()) {
                Provision::Provided
            } else {
                Provision::Missing
            },
        )
    }

    fn versions(&self, name: &Capability) -> Result<Vec<Requirement>, Refusal> {
        let state = self.world.get();
        let mut all = parsed(state.provided.iter().copied());
        if let Some(version) = state.installed.get(name.as_str()) {
            all.extend(parsed(
                [format!("{} = {version}-1", name.as_str()).as_str()],
            ));
        }
        Ok(all)
    }
}
