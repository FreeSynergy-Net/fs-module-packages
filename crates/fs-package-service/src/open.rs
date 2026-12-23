//! Pattern: Command (handler) - `package.open`: the program of an installed package a person may start. The module DECIDES (it has a
//! record of the package, or the catalog offers it and the system has it; the OS object finds the one file the package itself ships and checks it); the host STARTS it as the person,
//! in the person's session. The answer is `launch <absolute path>`: no argument, no environment, nothing a caller named.

use std::path::Path;
use std::sync::Arc;

use fs_kernel_catalogs::software::{OfferRef, PackageName};
use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Presence, Reply, Stamped};
use fs_lib_package_command::Launch;

use crate::actions::refused;
use crate::core::Unit;
use crate::desk::{Desk, blocking, package_command, reason, send};
use crate::handlers::{done, record};
use crate::system::OsObject;

/// The key of the question to the OS object that has the package.
const FIND: &str = "package.launchable";

/// The system that has `package`, which the catalog offers and this module has no record of.
async fn outside(
    unit: &Unit,
    package: &PackageName,
    sent: &Stamped,
) -> Result<Arc<dyn OsObject>, Refusal> {
    let missing = || Refusal::from_wire("not-installed", 409, "not-installed", None);
    let asked = OfferRef::any_source(package.clone());
    unit.offers.offer(&asked).await.map_err(|_| missing())?;
    let on = unit.desk.preferred()?;
    let (who, at, name, there) = (sent.who().clone(), sent.at(), package.clone(), on.clone());
    let now = blocking(move || Ok(Desk::presence(there.as_ref(), &name, &who, at)))
        .await
        .map_err(|stop| refused(&stop))?;
    if matches!(now, Presence::Present(_)) {
        Ok(on)
    } else {
        Err(missing())
    }
}

/// `package.open`.
pub(crate) struct Open;

impl Keyed for Open {
    fn key(&self) -> &'static str {
        "package.open"
    }
}

impl Handler<Unit> for Open {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let name = record(sent, false)?;
            let package = PackageName::new(name)
                .filter(|n| n.as_str() == name)
                .ok_or_else(|| {
                    Refusal::from_wire("bad-arguments", 400, "not a package name", None)
                })?;
            // a package this module installed, on the system that has it; else a package of the catalog that the
            // system has (what the Installed page lists as `not-ours`)
            let on = match unit.desk.records.of(&package).await? {
                Some(installed) => unit.desk.system(&installed.backend)?,
                None => outside(unit, &package, sent).await?,
            };
            let (who, at) = (sent.who().clone(), sent.at());
            let asked = package.clone();
            let found = blocking(move || {
                let command = package_command("Question", FIND).on(asked.as_str());
                let answer = send(on.as_ref(), &who, at, command);
                answer.map(|a| a.text).map_err(|r| reason("system", &r))
            })
            .await
            .map_err(|stop| refused(&stop))?;
            // the answer is read again as a launch: an absolute, clean path, or nothing
            let launch = found
                .strip_prefix("launch ")
                .and_then(|path| Launch::of(Path::new(path)));
            match launch {
                Some(launch) => Ok(done(name, &launch.reply())),
                None => Err(Refusal::from_wire("refused", 409, "no-launchable", None)),
            }
        })
    }
}
