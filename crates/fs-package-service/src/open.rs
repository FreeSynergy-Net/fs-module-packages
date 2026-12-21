//! Pattern: Command (handler) - `package.open`: the program of an installed package a person may start. The module DECIDES (it has a
//! record of the package, the OS object finds the one file the package itself ships and checks it); the host STARTS it as the person,
//! in the person's session. The answer is `launch <absolute path>`: no argument, no environment, nothing a caller named.

use std::path::Path;

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_catalogs::software::PackageName;
use fs_lib_package_command::Launch;

use crate::actions::refused;
use crate::core::Unit;
use crate::desk::{blocking, package_command, reason, send};
use crate::handlers::{done, record};

/// The key of the question to the OS object that has the package.
const FIND: &str = "package.launchable";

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
            // only a package this module installed, on the system that has it
            let installed = unit.desk.records.of(&package).await?;
            let installed = installed
                .ok_or_else(|| Refusal::from_wire("not-installed", 409, "not-installed", None))?;
            let on = unit.desk.system(&installed.backend)?;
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
