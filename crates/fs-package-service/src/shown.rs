//! Pattern: Value Object - what the person is shown before the yes: the names on the page, and the revision of the row of
//! an absent package, which stands for exactly that set (name, release and source of everything that would be
//! installed). The install command sends the revision back as `Invocation.expect`.

use fs_kernel_catalogs::software::{Offered, PackageName};
use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_signing::Digest;
use fs_package::{Machine, Reason, Stop};

use crate::desk::Desk;

/// Names as one line, as a page or a job writes them.
pub(crate) fn listed(names: &[PackageName]) -> String {
    let names: Vec<&str> = names.iter().map(PackageName::as_str).collect();
    names.join(", ")
}

/// The revision of the set of `first` and what comes `along` on this machine. The order does not count.
///
/// # Errors
/// `refused ...` when the gates let one of them not onto the machine.
pub(crate) fn revision(
    desk: &Desk,
    machine: &Machine,
    first: &Offered,
    along: &[Offered],
) -> Result<RevisionToken, Stop> {
    let mut lines = Vec::with_capacity(along.len() + 1);
    for one in std::iter::once(first).chain(along) {
        let release = desk.admitted(one.offer(), machine)?;
        lines.push(format!(
            "{}\0{}\0{}",
            one.offer().name.as_str(),
            release.as_str(),
            one.provenance().source().0,
        ));
    }
    lines.sort_unstable();
    let digest = Digest::of(lines.join("\n").as_bytes());
    RevisionToken::from_wire_text(&digest.to_string()).ok_or_else(|| Reason::new("check-failed"))
}

/// `set-changed` unless the sender saw exactly `now`; saying nothing is having seen nothing.
pub(crate) fn seen(expected: Option<&RevisionToken>, now: &RevisionToken) -> Result<(), Stop> {
    if expected == Some(now) {
        Ok(())
    } else {
        Err(Reason::new("set-changed"))
    }
}
