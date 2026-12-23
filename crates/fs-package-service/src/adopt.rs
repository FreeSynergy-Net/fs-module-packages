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

use fs_kernel_interfaces::module::{Context, Refusal};
use fs_kernel_types::Utc;
use fs_lib_package_command::{Fingerprint, Origin};
use fs_package::{Reason, Stop};

use crate::actions::Order;
use crate::desk::{Desk, blocking, package_command, send};
use crate::system::OsObject;

/// The command that says where an installed package came from.
const PACKAGE_ORIGIN: &str = "package.origin";

impl Desk {
    /// Where the installed package came from, asked with `package.origin` under the person who asks. A system that
    /// cannot be asked, refuses, or answers what does not parse exactly is [`Origin::Unknown`], never a guess. Blocking.
    pub(crate) fn origin(
        on: &dyn OsObject,
        package: &fs_kernel_catalogs::software::PackageName,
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

/// The OS object to update a package without a record on, or `not-installed` (the answer for a package nobody proved).
pub(crate) async fn adoptable(order: &Order) -> Result<Arc<dyn OsObject>, Refusal> {
    let not = || Refusal::from_wire("not-installed", 409, "not-installed", None);
    let on = order.desk.preferred().map_err(|_| not())?;
    let (asked, backend) = (order.clone(), on.clone());
    let proved = blocking(move || Ok(proven(backend.as_ref(), &asked))).await;
    if proved.unwrap_or(false) {
        Ok(on)
    } else {
        Err(not())
    }
}

/// Right before the switch: the system still proves our channel, AND the claim names the key that verified the file
/// about to be installed (`signer`, the fingerprint of the verified file). Another source otherwise. Blocking.
pub(crate) fn still_proven(on: &dyn OsObject, order: &Order, signer: &str) -> Result<(), Stop> {
    let origin = Desk::origin(on, &order.package, &order.who, order.at);
    let verified = Fingerprint::parse(signer).is_some_and(|key| origin.signed_by(&key));
    if verified && ours(on, &origin) {
        Ok(())
    } else {
        Err(Reason::new("other-source"))
    }
}
