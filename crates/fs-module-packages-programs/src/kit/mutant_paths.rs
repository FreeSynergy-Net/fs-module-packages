//! The broken processes of the mutants: short paths that break exactly one rule of the order.
//!
//! Pattern: Test Double (mutant) - each function is the happy path of one row with one rule broken; none of them is a process to use.
use super::world::World;
use crate::journal::Journal;
use crate::page::pages;
use crate::ports::attempt_of;
use crate::{
    Answer, BoundsData, CallContext, Cause, Change, Drained, Installed, InstalledRecord,
    JobFailure, JobKind, Owner, ParentCall, Reconciled, StoreFault, table,
};

/// Which rule the install path breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    /// The journal is NOT drained first.
    NoDrain,
    /// The lower withdraws are superseded in a write of their own.
    SupersedeApart,
    /// The commit goes before the installed record is written.
    CommitFirst,
    /// The calls go with the module's seat stamp, not the run stamp of the job.
    SeatStamp,
}

fn failed() -> JobFailure {
    JobFailure::because(Cause::Unreachable)
}

/// The happy path of an install with the rule of `knob` broken.
///
/// # Errors
/// Any answer but `Accepted`.
pub fn install(
    world: &World,
    owner: &Owner,
    parent: ParentCall,
    knob: Knob,
) -> Result<Installed, JobFailure> {
    let ports = world.ports();
    let _held = ports.store.lock().hold();
    let journal = if knob == Knob::NoDrain {
        Drained::default()
    } else {
        Journal::new(ports).drain_held()?
    };
    let (record, mut changes) = ports.begin(owner, JobKind::Install)?;
    let supersede = Change::SupersedeWithdraws(owner.clone(), record.generation);
    if knob != Knob::SupersedeApart {
        changes.push(supersede.clone());
    }
    ports.store.write(&changes)?;
    if knob == Knob::SupersedeApart {
        ports.store.write(&[supersede])?;
    }
    let call = ports
        .system
        .install(owner)
        .ok()
        .flatten()
        .ok_or_else(failed)?;
    let context = if knob == Knob::SeatStamp {
        CallContext::ModuleSeat
    } else {
        CallContext::InsideJob { parent }
    };
    let installed = Change::PutInstalled(InstalledRecord {
        owner: owner.clone(),
        generation: record.generation,
        programs: Some(call.clone()),
    });
    if ports.host.stage(&context, &call, attempt_of(&record)) != Answer::Accepted {
        return Err(failed());
    }
    if knob != Knob::CommitFirst {
        ports.store.write(std::slice::from_ref(&installed))?;
    }
    if ports.host.commit(&context, owner, attempt_of(&record)) != Answer::Accepted {
        return Err(failed());
    }
    if knob == Knob::CommitFirst {
        ports.store.write(&[installed])?;
    }
    ports.store.write(&[Change::DeleteJob(owner.clone())])?;
    Ok(Installed {
        generation: record.generation,
        journal,
    })
}

/// A drain that replays a withdraw with the generation the store holds NOW, not the one of the entry.
///
/// # Errors
/// The store failed.
pub fn drain_current(world: &World) -> Result<Drained, StoreFault> {
    let ports = world.ports();
    let mut drained = Drained::default();
    for entry in ports.store.journal()? {
        let now = ports.store.generation(&entry.owner)?;
        if ports.host.uninstall(
            &CallContext::ModuleSeat,
            &entry.owner,
            now,
            ports.store.table_generation()?,
        ) == Answer::Accepted
        {
            ports
                .store
                .write(&[Change::DeleteWithdraw(entry.owner, entry.generation)])?;
            drained.answered += 1;
        }
    }
    Ok(drained)
}

/// An uninstall that removes the files first and tells the host afterwards.
///
/// # Errors
/// Any answer but `Accepted`.
pub fn uninstall_files_first(
    world: &World,
    owner: &Owner,
    parent: ParentCall,
) -> Result<(), JobFailure> {
    let ports = world.ports();
    let _held = ports.store.lock().hold();
    let (record, changes) = ports.begin(owner, JobKind::Uninstall)?;
    ports.store.write(&changes)?;
    let _ = ports.system.remove(owner);
    let context = CallContext::InsideJob { parent };
    if ports
        .host
        .uninstall(&context, owner, record.generation, record.table_generation)
        != Answer::Accepted
    {
        return Err(failed());
    }
    ports.store.write(&[
        Change::DeleteInstalled(owner.clone()),
        Change::DeleteJob(owner.clone()),
    ])?;
    Ok(())
}

/// Which rule the sync path breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Break {
    /// The sync runs without the lock of jobs and syncs.
    Unlocked,
    /// Every page is sent, also after a page failed.
    GoOn,
    /// A page takes any number of packages.
    Unbounded,
    /// A table over the capacity is cut to it and sent.
    Truncate,
}

/// A reconcile that breaks the sync as `broken` says.
///
/// # Errors
/// The store failed.
pub fn reconcile(world: &World, broken: Break) -> Result<Reconciled, JobFailure> {
    let ports = world.ports();
    let held = (broken != Break::Unlocked).then(|| ports.store.lock().hold());
    let mut table = table(ports.store)?;
    if broken == Break::Truncate {
        table.packages.truncate(ports.bounds.capacity());
    }
    let data = BoundsData {
        page_packages: if broken == Break::Unbounded {
            usize::MAX
        } else {
            ports.bounds.data().page_packages
        },
        ..*ports.bounds.data()
    };
    let bounds = crate::Bounds::new(data).map_err(|_| failed())?;
    let pages = pages(&table, &bounds).map_err(|_| failed())?;
    ports
        .store
        .write(&[Change::TableGeneration(table.table_generation)])?;
    let (mut answer, mut sent) = (Answer::Accepted, 0);
    for page in &pages {
        let this = ports.host.sync(&CallContext::ModuleSeat, page);
        sent = page.page;
        if this != Answer::Accepted {
            answer = this;
            if broken != Break::GoOn {
                break;
            }
        }
    }
    drop(held);
    Ok(Reconciled::Sent {
        journal: Drained::default(),
        answer,
        sent: (sent, pages.last().map_or(0, |page| page.pages)),
    })
}
