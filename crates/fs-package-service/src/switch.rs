//! Pattern: Unit of Work - the files of one set go to the system under one name and are switched by ONE commit, or
//! not at all; a single file goes as it is. The one place that builds `package.install` / `package.update`.

use fs_kernel_interfaces::module::{Connection, Context};
use fs_kernel_interfaces::object::{ARG_DIGEST, ARG_TRANSACTION, ARG_VERSION, Command};
use fs_package::{Ready, Reason, Stop};

use crate::actions::Order;
use crate::desk::{Desk, package_command, reason, send};
use crate::system::OsObject;

impl Desk {
    /// The ONLY place that builds `package.install` / `package.update`: from a [`Ready`].
    fn command(key: &str, activity: &str, ready: &Ready) -> Command {
        package_command(activity, key)
            .on(ready.package().as_str())
            .arg(ARG_VERSION, ready.version().as_str())
            .arg(ARG_DIGEST, ready.digest().as_str())
    }

    /// Brings the set onto the system, holding every [`Ready`] until it answered. The `set` is taken by value: when
    /// this function returns (the command answered, or any refusal), every [`Ready`] is dropped, and a dropped one
    /// withdraws its bytes and signature and takes them off the shelf. Nothing waits on after the run (test
    /// `tests/door/shelf_empty.rs`). One file goes as it is; several are
    /// noted under `name` and switched by ONE `package.commit`, all under the sender of the command. The person may
    /// stop until right before the switch. Blocking.
    pub(crate) fn switch(
        key: &str,
        activity: &str,
        name: &str,
        set: Vec<Ready>,
        on: &dyn OsObject,
        order: &Order,
    ) -> Result<(), Stop> {
        // The job's own living connection: the sender's ends once the command answered, and the system takes a
        // transaction only over one that lives. Person and actor stay the sender's; this one lives as long as the job.
        let own = Connection::new();
        let who = job_sender(&order.who, &own)?;
        let run = |command| send(on, &who, order.at, command).map_err(|r| reason("system", &r));
        if let [ready] = set.as_slice() {
            order.stop.commit()?;
            return run(Self::command(key, activity, ready)).map(drop);
        }
        let commit = || package_command("Update", "package.commit").on(name);
        let noted = set
            .iter()
            .try_for_each(|ready| {
                run(Self::command(key, activity, ready).arg(ARG_TRANSACTION, name)).map(drop)
            })
            .and_then(|()| order.stop.commit());
        if let Err(why) = noted {
            // Withdrawn bytes switch nothing: the commit only takes the unfinished transaction away.
            drop(set);
            let _ = run(commit());
            return Err(why);
        }
        run(commit()).map(drop)
    }
}

/// The sender of work that outlives its connection: the person who sent the command, over `own`. A context keeps an old
/// tie, so it is built new. Only a person in person gets one: a run or a module seat is refused, never copied.
fn job_sender(sender: &Context, own: &Connection) -> Result<Context, Stop> {
    if !sender.in_person() {
        return Err(Reason::new("refused").with("human-only"));
    }
    let mut context = Context::from_connection(
        sender.caller().clone(),
        sender.actor(),
        sender.person().clone(),
    )
    .with_claimed(sender.claimed().clone());
    if let Some(program) = sender.program() {
        context = context.of_program(program.clone());
    }
    Ok(context.over(own))
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
