//! Pattern: Composition root – the one place the parts are put together from the dev start: the handover of the door, the dev feed
//! as the offer source, the accept-all signature port and the own-files target below a dev folder.

use std::path::PathBuf;
use std::sync::Arc;

use fs_package::view::Target;
use fs_package::{Gates, Kinds, Machine};

use crate::dev_feed::{DevFeed, TARGET};
use crate::door::Handover;
use crate::handler::ServiceHandler;
use crate::installer::Installer;
use crate::own_files::OwnFilesTarget;
use crate::signatures::{AcceptAll, gate_verifiers};

/// The variable of the door handover.
pub const DOOR: &str = "FS_DEV_DOOR";
/// The variable of the dev feed folder.
pub const FEED: &str = "FS_DEV_FEED";
/// The variable of the folder the packages are placed below.
pub const TREE: &str = "FS_DEV_TREE";

/// Why the service cannot be set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupRefused(pub String);

/// The service's installer over the fakes of the dev start.
///
/// # Errors
/// [`SetupRefused`] when the gates or the target cannot be made.
pub fn installer(feed: PathBuf, tree: &std::path::Path) -> Result<Installer, SetupRefused> {
    let no = |what: &str| SetupRefused(what.to_owned());
    // The own-files kind is the first (and only) installable kind: a program in a tar.gz.
    let kinds = Kinds::new(["program"], std::iter::empty::<&str>());
    let gates = Gates::standard(kinds, gate_verifiers()).map_err(|_| no("the gates"))?;
    let target = Target::parse(TARGET).map_err(|_| no("the target"))?;
    let place = OwnFilesTarget::below(tree).map_err(|refused| SetupRefused(refused.detail))?;
    Ok(Installer::new(
        gates,
        Machine::new(vec![target]),
        Box::new(DevFeed::in_folder(feed)),
        Arc::new(AcceptAll),
        Box::new(place),
    ))
}

/// The handler and the door handover of a dev start, read from the environment.
///
/// # Errors
/// [`SetupRefused`] naming the variable that is missing or bad.
pub fn from_environment() -> Result<(ServiceHandler, Handover), SetupRefused> {
    let var =
        |name: &str| std::env::var(name).map_err(|_| SetupRefused(format!("{name} is not set")));
    let door = Handover::parse(&var(DOOR)?).map_err(|_| SetupRefused(format!("{DOOR} is bad")))?;
    let installer = installer(PathBuf::from(var(FEED)?), &PathBuf::from(var(TREE)?))?;
    Ok((ServiceHandler::new(installer), door))
}
