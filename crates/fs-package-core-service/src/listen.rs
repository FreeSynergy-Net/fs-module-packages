//! Pattern: Facade over Template Method – listens on the module socket and serves every connection with the connector's loop and the
//! door client as the ONLY checker (`serve_host`): the handler sees a call only as `Verified`.

use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::Arc;

use fs_connection_local::frame::FrameError;
use fs_connection_local::{Audit, ConnectionFacts, accept};
use fs_door_client::{DoorClient, serve_host};

use crate::handler::ServiceHandler;
use crate::slots::{MAX_CONNECTIONS, Slots};

/// An audit that says nothing: the module host gives a service no output, and the audit lines of a real service go to the door's
/// log (a card). Not a feature: refusals are still the one refusal on the wire.
struct Silent;

impl Audit for Silent {
    fn refused(&self, _facts: &ConnectionFacts, _reason: &dyn std::fmt::Debug) {}
    fn declined(&self, _facts: &ConnectionFacts, _code: &str) {}
    fn dropped(&self, _facts: &ConnectionFacts, _why: &FrameError) {}
}

/// Listens on `socket` and serves each connection on a thread of its own; returns only when the socket cannot be bound or listened on.
///
/// # Errors
/// The error of the bind.
pub fn listen(socket: &Path, handler: ServiceHandler, door: DoorClient) -> std::io::Result<()> {
    let listener = UnixListener::bind(socket)?;
    let (handler, door) = (Arc::new(handler), Arc::new(door));
    let slots = Slots::new(MAX_CONNECTIONS);
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // past the bound the connection is closed at once (dropped), never served
        let Some(slot) = slots.take() else { continue };
        let (handler, door) = (Arc::clone(&handler), Arc::clone(&door));
        std::thread::spawn(move || {
            let _slot = slot;
            let mut link = fs_os_unix_peer::local_link(stream);
            if let Ok(accepted) = accept(&link) {
                let _ = serve_host(&mut link, &accepted, &door, handler.as_ref(), &Silent);
            }
        });
    }
    Ok(())
}
