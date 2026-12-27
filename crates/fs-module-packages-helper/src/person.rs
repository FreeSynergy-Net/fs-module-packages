//! Work done as the person who asked, never as root.
//!
//! Pattern: Run-as - the thread that reads the person's files first gives up root (real, effective and saved user id, the group, and every
//! supplementary group) and only then touches a path of the person, so the helper reads nothing the person could not read itself, and a link
//! or a file planted in the plan place cannot make root read something of another user. The change is per thread and the thread ends with
//! the work: the main thread keeps its rights for the install.

use std::thread;

use rustix::process::{Gid, Uid};
use rustix::thread::{set_thread_groups, set_thread_res_gid, set_thread_res_uid};

/// Runs `work` in a fresh thread whose user is `uid` and whose group is `gid` (the primary group of that person: see [`crate::person_gid`]),
/// with no supplementary group.
///
/// `None` when the thread could not give up root, or `work` did not finish: nothing may be read then.
pub fn as_person<T: Send + 'static>(
    uid: u32,
    gid: u32,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    thread::Builder::new()
        .name("person".to_owned())
        .spawn(move || {
            let (user, group) = (Uid::from_raw(uid), Gid::from_raw(gid));
            // supplementary groups first, then the group, then the user: after the user changes the process may no longer change the others
            set_thread_groups(&[]).ok()?;
            set_thread_res_gid(group, group, group).ok()?;
            set_thread_res_uid(user, user, user).ok()?;
            Some(work())
        })
        .ok()?
        .join()
        .ok()?
}
