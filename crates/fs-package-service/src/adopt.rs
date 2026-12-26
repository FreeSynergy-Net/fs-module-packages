//! When a package this module has NO record of may still be updated by it: only when its origin is PROVEN to be our channel.
//!
//! Pattern: Specification (one predicate, [`ours`]) + Adapter (the thin call of `package.origin`, under the person who asks).
//!
//! Fail closed. The origin the system reads from the installed file is an unverified claim, so it is never the security
//! on its own; it only decides whether the update is OFFERED and started. Everything that does not prove the signer is
//! "another source": the system cannot be asked, an unknown or unparsable answer, no signature, a foreign signer, a
//! repository alone (a repository name is a claim a person can edit and never counts). The update then runs the
//! ordinary signed fetch and verify, and right before the switch the claim must also name the key that verified the
//! new file ([`still_proven`]).

use std::sync::Arc;

use fs_kernel_catalogs::software::PackageName;
use fs_kernel_interfaces::module::{Context, Refusal};
use fs_kernel_interfaces::object::Presence;
use fs_kernel_types::Utc;
use fs_lib_package_command::{Fingerprint, Origin};
use fs_package::{Ready, Reason, Stop};

use crate::actions::Order;
use crate::desk::{Desk, blocking, package_command, send};
use crate::placing::presence;
use crate::system::OsObject;

/// The command that says where an installed package came from.
const PACKAGE_ORIGIN: &str = "package.origin";

impl Desk {
    /// Where the installed package came from, asked with `package.origin` under the person who asks. A system that
    /// cannot be asked, refuses, or answers what does not parse exactly is [`Origin::Unknown`], never a guess. Blocking.
    pub(crate) fn origin(
        on: &dyn OsObject,
        package: &PackageName,
        who: &Context,
        at: Utc,
    ) -> Origin {
        if !on.backend().serves(PACKAGE_ORIGIN) {
            return Origin::Unknown;
        }
        let command = package_command("Question", PACKAGE_ORIGIN).on(package.as_str());
        send(on, who, at, command).map_or(Origin::Unknown, |a| Origin::from_reply(&a.text))
    }
}

/// Whether `origin` proves the signer of our channel: some signature names the key the OS object says its channel is
/// signed with. Unknown, no signature and a repository alone never do; an OS object without a channel key never matches.
pub(crate) fn ours(on: &dyn OsObject, origin: &Origin) -> bool {
    on.channel_signer()
        .is_some_and(|signer| origin.signed_by(&signer))
}

/// Whether the system proves that the package `order` is about comes from our channel. Blocking.
pub(crate) fn proven(on: &dyn OsObject, order: &Order) -> bool {
    ours(on, &Desk::origin(on, &order.package, &order.who, order.at))
}

/// The OS object to update a package without a record on. `not-installed` when the system surely has nothing under the
/// name; `other-source` for a package that IS there and whose origin is not proven (unknown included).
pub(crate) async fn adoptable(order: &Order) -> Result<Arc<dyn OsObject>, Refusal> {
    let not = || Refusal::from_wire("not-installed", 409, "not-installed", None);
    let other = || Refusal::from_wire("rejected", 409, "other-source", None);
    let on = order.desk.preferred().map_err(|_| not())?;
    if matches!(presence(order, on.clone()).await, Ok(Presence::Absent)) {
        return Err(not());
    }
    let (asked, backend) = (order.clone(), on.clone());
    let proved = blocking(move || Ok(proven(backend.as_ref(), &asked))).await;
    if proved.unwrap_or(false) {
        Ok(on)
    } else {
        Err(other())
    }
}

/// Right before the switch, over the whole set about to be installed: EXACTLY ONE entry is the asked package (none or
/// several: `other-source`), the key that verified its file EQUALS the channel key in full, and the system still names
/// that key as the signer of what is installed. A file verified by any other trusted key (another source) never adopts.
/// Blocking.
pub(crate) fn still_proven(on: &dyn OsObject, order: &Order, set: &[Ready]) -> Result<(), Stop> {
    let other = || Reason::new("other-source");
    let entries = set.iter().map(|r| (r.package().as_str(), r.signer()));
    let signer = the_one(entries, order.package.as_str()).ok_or_else(other)?;
    let verified = Fingerprint::parse(signer).ok_or_else(other)?;
    if on.channel_signer().as_ref() != Some(&verified) {
        return Err(other());
    }
    let origin = Desk::origin(on, &order.package, &order.who, order.at);
    if origin.signed_by(&verified) {
        Ok(())
    } else {
        Err(other())
    }
}

/// The signer of the ONE entry that is `asked`; none or several: `None` (nothing is checked by guessing).
fn the_one<'a>(entries: impl Iterator<Item = (&'a str, &'a str)>, asked: &str) -> Option<&'a str> {
    let mut found = entries.filter(|(name, _)| *name == asked);
    match (found.next(), found.next()) {
        (Some((_, signer)), None) => Some(signer),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> PackageName {
        PackageName::new(text).unwrap()
    }

    #[test]
    fn exactly_one_entry_of_the_asked_package_counts() {
        let (tool, dep) = (name("tool"), name("dep"));
        let (tool, dep) = (tool.as_str(), dep.as_str());
        let one = [(tool, "a"), (dep, "b")];
        assert_eq!(the_one(one.into_iter(), tool), Some("a"));
        let none = [(dep, "b")];
        assert_eq!(the_one(none.into_iter(), tool), None);
        assert_eq!(the_one(std::iter::empty(), tool), None);
        let two = [(tool, "a"), (tool, "a")];
        assert_eq!(
            the_one(two.into_iter(), tool),
            None,
            "two entries of one package"
        );
    }
}
