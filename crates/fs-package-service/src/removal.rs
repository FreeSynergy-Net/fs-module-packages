//! Pattern: Command - the change that takes a package off the system (split from the changes that bring files).

use fs_kernel_catalogs::software::Offers;
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Presence;
use fs_package::{Reason, Stop};

use crate::actions::{Action, Later, Order, own, refused};
use crate::desk::{Desk, blocking, reason};
use crate::jobs::Job;
use crate::placing::{not_running, quiet};

/// `needed-by <program>`: the system would take every package that requires this one away with it.
async fn not_needed(order: &Order) -> Result<(), Stop> {
    let all = order.desk.records.installed().await;
    let all = all.map_err(|r| reason("records", &r))?;
    let needing = all
        .iter()
        .find(|r| r.name != order.package && r.requires.contains(&order.package));
    match needing {
        Some(by) => Err(Reason::new("needed-by").with(by.name.as_str())),
        None => Ok(()),
    }
}

/// `package.uninstall`: only what this module installed, while it does not run.
pub(crate) struct Uninstall;

impl Action for Uninstall {
    fn key(&self) -> &'static str {
        "package.uninstall"
    }

    /// Whatever this module installed, also when the system cannot be asked now.
    fn offered(&self, _: &Presence) -> bool {
        true
    }

    fn check<'a>(&'a self, order: &'a Order, _: &'a dyn Offers) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let (_, on) = own(order).await?;
            not_needed(order).await.map_err(|s| refused(&s))?;
            quiet(order, on).await.map_err(|s| refused(&s))
        })
    }

    fn work<'a>(
        &'a self,
        order: &'a Order,
        _: &'a dyn Offers,
        _: &'a mut Job,
    ) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let (_, on) = own(order).await.map_err(|r| reason("refused", &r))?;
            not_needed(order).await?;
            let at = order.clone();
            blocking(move || {
                not_running(&at, on.as_ref())?;
                at.stop.commit()?;
                Desk::remove(on.as_ref(), &at.package, &at.who, at.at)
            })
            .await?;
            let gone = order
                .desk
                .records
                .forget(order.who.person(), &order.package)
                .await;
            gone.map_err(|r| reason("removed-but-still-recorded", &r))
        })
    }
}
