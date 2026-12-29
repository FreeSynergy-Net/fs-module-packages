//! The seat records of the rig: an in-memory record per seat (the hosts it may be stamped for) and a fake guard that reads them.
//!
//! Pattern: Test Double (fake) – the idea of the door wiring kit's in-memory records, written here so that no test depends on an
//! unpublished crate; it knows only the one rule the rows need: a stamp for a seat whose record does not list the host is declined.

use fs_connection_local_contract::Acting;
use fs_connection_local_contract::names::{HostName, ParticipantName};
use fs_core_value::CheckedName as _;
use fs_door_service::{Decider, Declined, MintRequest};

/// The records of the seats: seat name and the hosts its record allows.
pub struct SeatRecords(Vec<(String, Vec<String>)>);

impl SeatRecords {
    /// No record at all.
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// One more record.
    pub fn seat(mut self, name: &str, hosts: &[&str]) -> Self {
        self.0.push((
            name.to_owned(),
            hosts.iter().map(|host| (*host).to_owned()).collect(),
        ));
        self
    }

    /// The hosts the record of `seat` allows; empty when the seat has no record.
    pub fn audiences(&self, seat: &ParticipantName) -> Vec<HostName> {
        self.0
            .iter()
            .filter(|(name, _)| *name == seat.to_string())
            .flat_map(|(_, hosts)| hosts)
            .filter_map(|host| HostName::parse(host).ok())
            .collect()
    }
}

/// The fake guard: an ask with a seat passes only for a host its record lists; an ask without a seat (a person) has no record to read.
pub struct RecordGuard;

impl Decider for RecordGuard {
    fn decide(&self, ask: &MintRequest, _origin: Acting, _epoch: u64) -> Result<(), Declined> {
        match ask.seat {
            Some(_) if !ask.audiences.contains(&ask.audience) => {
                Err(Declined("audience-not-in-record"))
            }
            _ => Ok(()),
        }
    }
}
