//! Pattern: Template Method - before a file is handed to the system as administrator, every requirement that is OURS
//! must already be there. The OS object answers the questions as the person; what counts as ours is data ([`Ours`]).
//! The check is a courtesy (no root dialog wasted); the package manager stays the judge of everything else.

use std::collections::BTreeSet;

use fs_os_rpm::{Capability, Provision, Requirement};
use fs_package::{Ready, Reason, Stop};

use crate::desk::{Desk, reason};
use crate::system::OsObject;

/// Which capability names are ours: those that start with one of the prefixes of the table.
#[derive(Debug, Clone)]
pub(crate) struct Ours(Vec<String>);

impl Ours {
    pub(crate) fn new<'a>(prefixes: impl IntoIterator<Item = &'a str>) -> Self {
        Self(prefixes.into_iter().map(str::to_owned).collect())
    }

    fn counts(&self, capability: &Capability) -> bool {
        self.0
            .iter()
            .any(|p| capability.as_str().starts_with(p.as_str()))
    }
}

impl Desk {
    /// Refuses `needs <name> ...` for every capability of ours the file requires and the system lacks. A system that
    /// cannot be asked, or an answer that cannot be read, refuses too (`requires-unknown`): never "probably there".
    /// Blocking, no root rights; the bytes are the checked ones of the [`Ready`].
    pub(crate) fn needs_met(&self, on: &dyn OsObject, ready: &Ready) -> Result<(), Stop> {
        let Some(system) = on.requirements() else {
            return Ok(());
        };
        let unknown = |why: &fs_interfaces::module::Refusal| reason("requires-unknown", why);
        let asked = system.of(ready.staged()).map_err(|why| unknown(&why))?;
        let ours: BTreeSet<&Capability> = asked
            .iter()
            .filter_map(Requirement::capability)
            .filter(|c| self.ours.counts(c))
            .collect();
        let mut missing = Reason::new("needs");
        let mut lacking = false;
        for capability in ours {
            match system.provided(capability).map_err(|why| unknown(&why))? {
                Provision::Provided => {}
                Provision::Missing => {
                    missing = missing.with(capability.as_str());
                    lacking = true;
                }
            }
        }
        if lacking { Err(missing) } else { Ok(()) }
    }
}
