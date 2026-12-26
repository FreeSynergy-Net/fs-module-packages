//! The door side of the rig: the door's clock, decider, peer facts and audit, and the mint request of a caller for one connection.
//!
//! Pattern: Test Fixture (the parts of the REAL door the rows need, with fixed facts).

use std::os::unix::net::UnixStream;
use std::time::Duration;

use fs_core_connector::{Audit, ConnectionFacts, PeerLookup, Signed};
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_service::{MintRequest, Minter};
use fs_core_os::PeerError;
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{CheckedName as _, PartyKind, PersonRef, Reference};

use super::WORKFLOW_HOST_SEAT;
use super::seats::{RecordGuard, SeatRecords};

/// The package host's name as the audience of the stamps.
pub const HOST: &str = "host-packages";

pub struct Clock;

impl TicksSource for Clock {
    fn read(&self) -> Option<(BootId, Ticks)> {
        Some((
            BootId::parse("boot-1").ok()?,
            Ticks::since_boot(Duration::from_secs(200)),
        ))
    }
}

/// The seat records of the rig (see `seats.rs`): who may be stamped for which host. The door of a row reads the audiences of the
/// seat's own record, and the fake guard declines a stamp for a host the record does not list.
fn records() -> SeatRecords {
    SeatRecords::new()
        .seat(WORKFLOW_HOST_SEAT, &[HOST])
        .seat("other-host", &[HOST])
}

fn peer() -> PeerFacts {
    PeerFacts {
        uid: 1000,
        pid: 42,
        started: Ticks::since_boot(Duration::from_millis(5)),
    }
}

pub struct Same;

impl PeerLookup for Same {
    fn facts(&self, _socket: &UnixStream) -> Result<PeerFacts, PeerError> {
        Ok(peer())
    }
    fn same_user(&self, _peer: &PeerFacts) -> bool {
        true
    }
}

pub struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _facts: &ConnectionFacts, _reason: &dyn std::fmt::Debug) {}
    fn declined(&self, _facts: &ConnectionFacts, _code: &str) {}
    fn dropped(&self, _facts: &ConnectionFacts, _why: &fs_core_connector::frame::FrameError) {}
}

/// Who calls: a machine seat of this name, the same while the host's door client heard no epoch (writes stopped), a seat name
/// with another acting (`Person`, `Ai`), a run asked by the seat of this name, or a person without a seat.
#[derive(Clone, Copy)]
pub enum Caller {
    Seat(&'static str),
    Stopped(&'static str),
    Acting(&'static str, Acting),
    Run(&'static str),
    Person,
}

impl Caller {
    /// Whether the host's door client hears the door's epoch (without it, writes stay closed).
    pub const fn hears(self) -> bool {
        !matches!(self, Self::Stopped(_))
    }
}

/// The stamp the door makes for `caller` on `connection` (a run: a person's call to the seat as the parent, then the run of it).
pub fn stamp(minter: &Minter, caller: Caller, connection: ConnectionId) -> Signed {
    let Caller::Run(name) = caller else {
        return minter.mint(&ask(caller, connection), &RecordGuard).unwrap();
    };
    let parent = MintRequest {
        audience: HostName::parse(name).unwrap(),
        ..ask(Caller::Person, connection)
    };
    let parent = minter.mint(&parent, &RecordGuard).unwrap();
    let run = MintRequest {
        caller: reference("urn:uuid:0193a5c0-7d3e-7000-8000-0000000000aa"),
        ..ask(Caller::Seat(name), connection)
    };
    minter.mint_run(&run, &parent, &RecordGuard).unwrap()
}

fn reference(text: &str) -> Reference {
    Reference::parse(text).unwrap()
}

fn owner() -> PersonRef {
    PersonRef {
        id: reference("person:a"),
        kind: PartyKind::Person,
        frozen_copy: None,
    }
}

fn ask(caller: Caller, connection: ConnectionId) -> MintRequest {
    let (who, acting, seat, principal) = match caller {
        Caller::Seat(name) | Caller::Stopped(name) | Caller::Run(name) => (
            reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-00000000f002"),
            Acting::Machine,
            Some(ParticipantName::parse(name).unwrap()),
            Some(owner()),
        ),
        Caller::Acting(name, acting) => (
            reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-00000000f003"),
            acting,
            Some(ParticipantName::parse(name).unwrap()),
            Some(owner()),
        ),
        Caller::Person => (reference("person:a"), Acting::Person, None, None),
    };
    let audiences = seat
        .as_ref()
        .map_or_else(Vec::new, |name| records().audiences(name));
    MintRequest {
        caller: who,
        acting,
        seat,
        delegated: None,
        audience: HostName::parse(HOST).unwrap(),
        audiences,
        home: None,
        principal,
        peer: peer(),
        connection,
    }
}
