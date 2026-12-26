//! The door side of the rig: the door's clock, decider, peer facts and audit, and the mint request of a caller for one connection.
//!
//! Pattern: Test Fixture (the parts of the REAL door the rows need, with fixed facts).

use std::os::unix::net::UnixStream;
use std::time::Duration;

use fs_core_connector::{Audit, ConnectionFacts, PeerLookup};
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_service::{Decider, Declined, MintRequest};
use fs_core_os::PeerError;
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{CheckedName as _, PartyKind, PersonRef, Reference};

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

pub struct Yes;

impl Decider for Yes {
    fn decide(&self, _ask: &MintRequest, _epoch: u64) -> Result<(), Declined> {
        Ok(())
    }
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

/// Who calls: a machine seat of this name, or a person.
#[derive(Clone, Copy)]
pub enum Caller {
    Seat(&'static str),
    Person,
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

pub fn ask(caller: Caller, connection: ConnectionId) -> MintRequest {
    let (who, acting, seat, principal) = match caller {
        Caller::Seat(name) => (
            reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-00000000f002"),
            Acting::Machine,
            Some(ParticipantName::parse(name).unwrap()),
            Some(owner()),
        ),
        Caller::Person => (reference("person:a"), Acting::Person, None, None),
    };
    MintRequest {
        caller: who,
        acting,
        seat,
        delegated: None,
        audience: HostName::parse(HOST).unwrap(),
        home: None,
        principal,
        peer: peer(),
        connection,
    }
}
