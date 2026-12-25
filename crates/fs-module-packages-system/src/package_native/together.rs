//! The rules around SEVERAL packages of one [`Native`]: one run for many, and the commit that puts back what was switched.
//!
//! Pattern: Unit of Work - `commit` applies orders as one: every item is checked again, all are switched, and when not all arrive what was
//! switched is put back. Part of the rules of `package_native.rs` (child module: it sees the private state of [`Native`]).

use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};

use super::{Native, Start, is_at};
use crate::{Order, OsRefusal, PackageName, PackageSystem, Presence, Privilege, RootRun};

impl<S: PackageSystem> Native<S> {
    /// Switches all `orders` in ONE run of the system, keeping the fact of each as [`Native::place`] does. `None`: the system
    /// cannot, and they are placed one by one.
    pub fn place_together(
        &self,
        orders: &[Order<'_>],
        privilege: &dyn Privilege,
    ) -> Option<Result<(), OsRefusal>> {
        let tool = self.system.together()?;
        Some(self.at_once(tool, orders, privilege))
    }

    fn at_once(
        &self,
        tool: &dyn crate::Together,
        orders: &[Order<'_>],
        privilege: &dyn Privilege,
    ) -> Result<(), OsRefusal> {
        let files = orders
            .iter()
            .map(|o| self.ready(o))
            .collect::<Result<Vec<_>, _>>()?;
        let operands = files
            .iter()
            .map(|f| f.operand().ok_or_else(|| OsRefusal::failed("no-operand")))
            .collect::<Result<Vec<_>, _>>()?;
        if orders.iter().any(|o| o.staged().withdrawn()) {
            return Err(OsRefusal::cancelled());
        }
        for order in orders {
            let before = self.system.state(order.name())?;
            self.keep(order.name(), Some(before));
        }
        tool.install(&operands, RootRun::new(privilege))
    }

    /// Makes the system `to`. Only the commands behind their rules call this: the way back goes only to what the last switch replaced.
    ///
    /// # Errors
    /// The system cannot go there.
    pub fn go_back(
        &self,
        name: &PackageName,
        to: &Presence,
        privilege: &dyn Privilege,
    ) -> Result<(), OsRefusal> {
        match to {
            Presence::Absent if self.system.state(name)? == Presence::Absent => Ok(()),
            Presence::Absent => self.take_away(name, privilege),
            Presence::Present(_) | Presence::Unknown => Err(OsRefusal::forbidden("not-restored")),
        }
    }

    /// Takes the package away; only a name that is installed exactly so reaches the package manager. The person's data is never touched.
    ///
    /// # Errors
    /// `not-found`, or the refusal of the system.
    pub fn remove(&self, name: &PackageName, privilege: &dyn Privilege) -> Result<(), OsRefusal> {
        if self.system.state(name)? == Presence::Absent {
            return Err(OsRefusal::not_found("not-installed"));
        }
        self.take_away(name, privilege)
    }

    /// A removal that says it went well must have taken the package away; else it is told and the fact stays.
    fn take_away(&self, name: &PackageName, privilege: &dyn Privilege) -> Result<(), OsRefusal> {
        self.system.remove(name, RootRun::new(privilege))?;
        match self.system.state(name) {
            Ok(Presence::Absent) => Ok(()),
            _ => Err(OsRefusal::failed("not-as-asked")),
        }
    }

    /// The fact of the way back: what the last switch replaced; `None`: nothing is known, so there is no way back.
    #[must_use]
    pub fn replaced(&self, name: &PackageName) -> Option<Presence> {
        self.facts().get(name.as_str()).cloned()
    }

    /// Keeps the fact; `None` drops it.
    pub fn keep(&self, name: &PackageName, fact: Option<Presence>) {
        match fact {
            Some(state) => self.facts().insert(name.as_str().to_owned(), state),
            None => self.facts().remove(name.as_str()),
        };
    }

    pub(super) fn facts(&self) -> MutexGuard<'_, BTreeMap<String, Presence>> {
        self.replaced.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Pattern: Unit of Work - applies `orders` as one commit: every item is checked again, all are switched, and when not all
    /// arrive what was switched is put back. Answers what was applied, `name=version` each.
    ///
    /// # Errors
    /// `cancelled` when any offer was withdrawn; the refusal of the first failing step; `failed` naming where every package stands
    /// when something could not be put back.
    pub fn commit(
        &self,
        orders: &[Order<'_>],
        privilege: &dyn Privilege,
    ) -> Result<String, OsRefusal> {
        let withdrawn = || orders.iter().any(|o| o.staged().withdrawn());
        if withdrawn() {
            return Err(OsRefusal::cancelled());
        }
        // nothing is switched before every item passed again
        for order in orders {
            self.look(order)?;
        }
        let start = orders
            .iter()
            .map(|o| {
                Ok(Start {
                    before: self.system.state(o.name())?,
                    earlier: self.replaced(o.name()),
                })
            })
            .collect::<Result<Vec<_>, OsRefusal>>()?;
        match self
            .switch(orders, &withdrawn, privilege)
            .and_then(|()| self.arrived(orders))
        {
            Ok(()) => Ok(list(
                orders.iter().map(|o| (o.name(), o.version().to_string())),
            )),
            Err(why) => Err(self.put_back(orders, &start, why, privilege)),
        }
    }

    fn switch(
        &self,
        orders: &[Order<'_>],
        cancel: &dyn Fn() -> bool,
        privilege: &dyn Privilege,
    ) -> Result<(), OsRefusal> {
        if cancel() {
            return Err(OsRefusal::cancelled());
        }
        if let Some(at_once) = self.place_together(orders, privilege) {
            return at_once;
        }
        for order in orders {
            if cancel() {
                return Err(OsRefusal::cancelled());
            }
            self.place(order, privilege)?;
        }
        Ok(())
    }

    /// Every package is at its version, whatever the run said.
    fn arrived(&self, orders: &[Order<'_>]) -> Result<(), OsRefusal> {
        let there = |o: &Order<'_>| self.system.state(o.name()).is_ok_and(|s| is_at(&s, o));
        if orders.iter().all(there) {
            Ok(())
        } else {
            Err(OsRefusal::failed("not-as-asked"))
        }
    }

    /// Puts back what was switched. All as before: the answer is `why`. Else `failed` names where every package stands; the
    /// way-back fact of a package that stays switched keeps saying what it replaced.
    fn put_back(
        &self,
        orders: &[Order<'_>],
        start: &[Start],
        why: OsRefusal,
        privilege: &dyn Privilege,
    ) -> OsRefusal {
        let as_before = |name: &PackageName, s: &Start| {
            self.system.state(name).is_ok_and(|now| now == s.before)
        };
        // again while something moves: one package may hold another
        let mut moved = true;
        while moved {
            moved = false;
            for (order, s) in orders.iter().zip(start).rev() {
                let name = order.name();
                // the rule of the way back holds here too: only to what the switch replaced
                if self.system.state(name).is_ok_and(|now| now != s.before)
                    && self.replaced(name).as_ref() == Some(&s.before)
                    && self.go_back(name, &s.before, privilege).is_ok()
                    && as_before(name, s)
                {
                    moved = true;
                }
            }
        }
        let mut all_back = true;
        for (order, s) in orders.iter().zip(start) {
            if as_before(order.name(), s) {
                // as if never switched: the fact from before holds again
                self.keep(order.name(), s.earlier.clone());
            } else {
                all_back = false;
            }
        }
        if all_back {
            return why;
        }
        let stands = list(orders.iter().map(|o| {
            let at = match self.system.state(o.name()) {
                Ok(Presence::Absent) => "absent".to_owned(),
                Ok(Presence::Present(v)) => v.as_str().to_owned(),
                Ok(Presence::Unknown) | Err(_) => "unknown".to_owned(),
            };
            (o.name(), at)
        }));
        OsRefusal::failed(&format!("not-put-back: {stands}"))
    }
}

fn list<'a>(of: impl Iterator<Item = (&'a PackageName, String)>) -> String {
    of.map(|(name, at)| format!("{}={at}", name.as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}
