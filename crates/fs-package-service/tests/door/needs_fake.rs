//! Pattern: Test double - what the pretended `rpm -qp --requires` and `rpm -q --whatprovides` say. The system provides
//! what is installed; every asking is counted, so a test can say "never asked".

use fs_interfaces::module::Refusal;
use fs_kernel_signing::Staged;
use fs_os_rpm::{Capability, Provision, Requirement, Requirements};

use super::Machine;

impl Requirements for Machine {
    fn of(&self, _: &Staged) -> Result<Vec<Requirement>, Refusal> {
        let mut state = self.world.get();
        state.asked += 1;
        Ok(state
            .needs
            .iter()
            .filter_map(|n| Requirement::parse(n))
            .collect())
    }

    fn provided(&self, name: &Capability) -> Result<Provision, Refusal> {
        let there = self.world.get().installed.contains_key(name.as_str());
        Ok(if there {
            Provision::Provided
        } else {
            Provision::Missing
        })
    }
}
