//! Pattern: Unit of Work - the files of one set go to the system under one name and are switched by ONE commit, or
//! not at all; a single file goes as it is. The one place that builds `package.install` / `package.update`.

use fs_interfaces::object::{ARG_DIGEST, ARG_TRANSACTION, ARG_VERSION, Command};
use fs_package::{Ready, Stop};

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

    /// Brings the set onto the system, holding every [`Ready`] until it answered. One file goes as it is; several are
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
        let run =
            |command| send(on, &order.who, order.at, command).map_err(|r| reason("system", &r));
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
