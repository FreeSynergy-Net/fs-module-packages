//! Pattern: Composition root – the one place the parts are put together from the dev start: the handover of the door, the dev feed
//! as the offer source, the accept-all signature port and the own-files target below a dev folder. The dev start is described by a
//! file in the module folder, because a started service gets nothing but its socket and the module host passes no other data.

use std::path::{Component, Path, PathBuf};

use fs_package::view::Target;
use fs_package::{Gates, Kinds, Machine, ReleaseKeys};

use crate::dev_feed::{DevFeed, TARGET};
use crate::door::Handover;
use crate::handler::ServiceHandler;
use crate::installer::Installer;
use crate::own_files::OwnFilesTarget;
use crate::ports::{Signatures, SystemClock};
use crate::record_host::dev_records;
use crate::signatures::accept_all;
use crate::trusted_file::read_trusted;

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
    let checks = accept_all();
    let gates = Gates::standard(kinds, checks.clone()).map_err(|_| no("the gates"))?;
    let target = Target::parse(TARGET).map_err(|_| no("the target"))?;
    let place = OwnFilesTarget::below(tree).map_err(|refused| SetupRefused(refused.detail))?;
    Ok(Installer::new(
        gates,
        Machine::new(vec![target]),
        Box::new(DevFeed::in_folder(feed)),
        Signatures {
            checks,
            keys: ReleaseKeys::default(),
            clock: Box::new(SystemClock),
        },
        Box::new(place),
    ))
}

/// The most bytes of the handover file.
pub const HANDOVER_MAX: u64 = 4096;

/// Whether `path` lies inside `root`: absolute, in plain form (no `.` or `..` part), and below `root` by its parts. Nothing is looked
/// up on disk; a link inside the root is the business of the trusted folder check of the target.
#[must_use]
pub fn inside(root: &Path, path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|part| !matches!(part, Component::CurDir | Component::ParentDir))
        && path.starts_with(root)
}

/// The handler and the door handover of a dev start, read from the handover file in the module folder (where the program file is)
/// through the trusted open. The feed folder and the tree folder it names must lie inside `root`, the ONE dev root.
///
/// # Errors
/// [`SetupRefused`] naming the line that is missing or bad, or the file that is not trusted.
pub fn from_folder(folder: &Path, root: &Path) -> Result<(ServiceHandler, Handover), SetupRefused> {
    let text = read_trusted(&folder.join(HANDOVER), HANDOVER_MAX)
        .map_err(|why| SetupRefused(format!("{HANDOVER} is not trusted: {why:?}")))?;
    let line = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .ok_or_else(|| SetupRefused(format!("{name} is not in {HANDOVER}")))
    };
    let door =
        Handover::parse(line("door")?).map_err(|_| SetupRefused("door is bad".to_owned()))?;
    let (feed, tree) = (Path::new(line("feed")?), Path::new(line("tree")?));
    if !inside(root, feed) || !inside(root, tree) {
        return Err(SetupRefused(
            "feed or tree is outside the dev root".to_owned(),
        ));
    }
    let installer = installer(feed.to_path_buf(), tree)?;
    let records = dev_records().map_err(|refused| SetupRefused(refused.0))?;
    Ok((ServiceHandler::new(installer, Box::new(records)), door))
}
