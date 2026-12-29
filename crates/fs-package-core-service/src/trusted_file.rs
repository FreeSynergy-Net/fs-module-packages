//! Pattern: Guard – reads a small file only when it is the file it claims to be: the folder on the way is trusted (`fs-core-os`), the
//! file is opened ONCE without following a link, and every question is asked of that open handle: a regular file, owned by this user,
//! not readable or writable by group or others, and not longer than the bound. The same rules as the door key file.

use std::fs::OpenOptions;
use std::io::Read as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::Path;

/// Why a file was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Untrusted {
    /// A folder on the way is not trusted (a link, another owner, writable by others).
    Folder,
    /// The file is missing, is a link, or cannot be opened.
    Missing,
    /// Not a regular file, not owned by this user, or open to group or others.
    Unsafe,
    /// Longer than the bound.
    TooLong,
    /// Not text.
    NotText,
}

/// The facts of an opened file against the rules; the owner is a parameter so a twin row can say "another user".
///
/// # Errors
/// [`Untrusted::Unsafe`] or [`Untrusted::TooLong`].
pub const fn judge(
    regular: bool,
    owner: u32,
    me: u32,
    mode: u32,
    len: u64,
    max: u64,
) -> Result<(), Untrusted> {
    if !regular || owner != me || mode & 0o077 != 0 {
        return Err(Untrusted::Unsafe);
    }
    if len > max {
        return Err(Untrusted::TooLong);
    }
    Ok(())
}

/// Whether the folder `path` is trusted: every part of the way is ours or root's, no link, nothing others can write (the trusted-path
/// part of the node of this build).
///
/// # Errors
/// [`Untrusted::Folder`] when the node refuses the way or has no such rule: fail closed.
pub fn trusted_folder(path: &Path) -> Result<(), Untrusted> {
    fs_os_unix_peer::this_node()
        .trusted_path()
        .judge(
            path,
            &fs_core_os::PathFloor::Person,
            fs_core_os::PathTarget::Folder,
        )
        .map(drop)
        .map_err(|_| Untrusted::Folder)
}

/// Reads the text file `path` of at most `max` bytes, trusted as described in the module.
///
/// # Errors
/// [`Untrusted`].
pub fn read_trusted(path: &Path, max: u64) -> Result<String, Untrusted> {
    let folder = path.parent().ok_or(Untrusted::Folder)?;
    trusted_folder(folder)?;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(i32::try_from(rustix::fs::OFlags::NOFOLLOW.bits()).unwrap_or(0))
        .open(path)
        .map_err(|_| Untrusted::Missing)?;
    let meta = file.metadata().map_err(|_| Untrusted::Missing)?;
    judge(
        meta.is_file(),
        meta.uid(),
        rustix::process::geteuid().as_raw(),
        meta.mode(),
        meta.len(),
        max,
    )?;
    let mut text = String::new();
    // one byte more than the bound: a file that grew since the look is refused, never cut
    file.by_ref()
        .take(max + 1)
        .read_to_string(&mut text)
        .map_err(|_| Untrusted::NotText)?;
    if text.len() as u64 > max {
        return Err(Untrusted::TooLong);
    }
    Ok(text)
}
