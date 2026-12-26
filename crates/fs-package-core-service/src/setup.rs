//! Pattern: Composition root – the one place the parts are put together from the dev start: the handover of the door, the dev feed
//! as the offer source, the accept-all signature port and the own-files target below a dev folder. The dev start is described by a
//! file in the module folder, because a started service gets nothing but its socket and the module host passes no other data.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fs_package::view::Target;
use fs_package::{Gates, Kinds, Machine};

use crate::dev_feed::{DevFeed, TARGET};
use crate::door::Handover;
use crate::handler::ServiceHandler;
use crate::installer::Installer;
use crate::own_files::OwnFilesTarget;
use crate::signatures::{AcceptAll, gate_verifiers};

/// The file next to the program file of the service that carries the dev handover: one `name=value` per line, the names `door` (see
/// [`Handover`]), `feed` (the folder of the dev feed) and `tree` (the folder the packages are placed below).
pub const HANDOVER: &str = "dev-handover.txt";

/// Why the service cannot be set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupRefused(pub String);

/// The service's installer over the fakes of the dev start.
///
/// # Errors
/// [`SetupRefused`] when the gates or the target cannot be made.
pub fn installer(feed: PathBuf, tree: &Path) -> Result<Installer, SetupRefused> {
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

/// The handler and the door handover of a dev start, read from the handover file in the module folder (where the program file is).
///
/// # Errors
/// [`SetupRefused`] naming the line that is missing or bad.
pub fn from_folder(folder: &Path) -> Result<(ServiceHandler, Handover), SetupRefused> {
    let text = std::fs::read_to_string(folder.join(HANDOVER))
        .map_err(|_| SetupRefused(format!("{HANDOVER} cannot be read")))?;
    let line = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .ok_or_else(|| SetupRefused(format!("{name} is not in {HANDOVER}")))
    };
    let door =
        Handover::parse(line("door")?).map_err(|_| SetupRefused("door is bad".to_owned()))?;
    let installer = installer(PathBuf::from(line("feed")?), Path::new(line("tree")?))?;
    Ok((ServiceHandler::new(installer), door))
}
