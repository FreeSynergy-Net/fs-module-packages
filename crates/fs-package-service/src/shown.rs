//! Pattern: Value Object - the set of packages a person was shown as coming along: written on the page, sent back with
//! the install command (the carried argument `with`), and compared with what would be installed now.

use std::collections::BTreeSet;

use fs_interfaces::module::{Refusal, Value};
use fs_kernel_catalogs::software::{Offered, PackageName};
use fs_package::{Reason, Stop};

/// The one name of the value on the page and of the argument of the command.
pub(crate) const WITH: &str = "with";

/// The names, without order. Empty: the person was shown nothing that comes along.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shown(BTreeSet<String>);

/// Names as one line, as a page or a job writes them.
pub(crate) fn listed(names: &[PackageName]) -> String {
    let names: Vec<&str> = names.iter().map(PackageName::as_str).collect();
    names.join(", ")
}

fn bad(why: &str) -> Refusal {
    Refusal::of("bad-arguments", 400, why)
}

impl Shown {
    /// What the arguments of an install say was shown: the line of the page, unchanged. No argument = nothing shown.
    ///
    /// # Errors
    /// `bad-arguments` for any other argument, a second `with`, or a word that is not a package name.
    pub(crate) fn read(args: &[Value]) -> Result<Self, Refusal> {
        let line = match args {
            [] => return Ok(Self::default()),
            [one] if one.path == WITH => one.text.as_str(),
            _ => return Err(bad("this command takes only `with`")),
        };
        let words = line.split(',').map(str::trim).filter(|w| !w.is_empty());
        let names = words.map(|w| {
            let name = PackageName::new(w).filter(|n| n.as_str() == w);
            name.map(|n| n.as_str().to_owned())
                .ok_or_else(|| bad("not a package name"))
        });
        names.collect::<Result<_, _>>().map(Self)
    }

    /// `set-changed` unless exactly these come along.
    pub(crate) fn holds(&self, along: &[Offered]) -> Result<(), Stop> {
        let now = along.iter().map(|o| o.offer().name.as_str());
        if now.collect::<BTreeSet<_>>() == self.0.iter().map(String::as_str).collect() {
            Ok(())
        } else {
            Err(Reason::new("set-changed"))
        }
    }
}
