//! Pattern: Adapter – the door client of this service from the handover of the dev start.
//!
//! FAKE handover: the module host will give each service the public key of the door and the epoch events itself (a card of the module
//! host); until then a dev start gives them in the line `door=` of the handover file: `<audience>:<public key, 64 hex>:<epoch event and its 64
//! signature bytes, hex>`. The key is the PUBLIC key; nothing private reaches this process.

use std::sync::Arc;

use ed25519_dalek::VerifyingKey;
use fs_core_door_client::{DoorClient, SignedEpoch};
use fs_core_os::BootClock;

/// Why the handover could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadHandover;

/// The door facts of a dev start.
#[derive(Clone, Debug)]
pub struct Handover {
    audience: String,
    key: VerifyingKey,
    epoch: SignedEpoch,
}

impl Handover {
    /// Reads the value of the `door` line.
    ///
    /// # Errors
    /// [`BadHandover`] when a part is missing, is not hex, or is not a key.
    pub fn parse(text: &str) -> Result<Self, BadHandover> {
        let mut parts = text.split(':');
        let (Some(audience), Some(key), Some(epoch), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(BadHandover);
        };
        let key: [u8; 32] = unhex(key)?.try_into().map_err(|_| BadHandover)?;
        let mut bytes = unhex(epoch)?;
        let at = bytes.len().checked_sub(64).ok_or(BadHandover)?;
        let signature: [u8; 64] = bytes.split_off(at).try_into().map_err(|_| BadHandover)?;
        Ok(Self {
            audience: audience.to_owned(),
            key: VerifyingKey::from_bytes(&key).map_err(|_| BadHandover)?,
            epoch: SignedEpoch { bytes, signature },
        })
    }

    /// The door client of this host, with the epoch event already heard (so writes are open until the life ceiling).
    ///
    /// # Errors
    /// [`BadHandover`] when the epoch event is not believed.
    pub fn client(&self) -> Result<DoorClient, BadHandover> {
        let client = DoorClient::new(self.key, &self.audience, Arc::new(BootClock));
        client.hear_epoch(&self.epoch).map_err(|_| BadHandover)?;
        Ok(client)
    }
}

fn unhex(text: &str) -> Result<Vec<u8>, BadHandover> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err(BadHandover);
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).map_err(|_| BadHandover))
        .collect()
}
