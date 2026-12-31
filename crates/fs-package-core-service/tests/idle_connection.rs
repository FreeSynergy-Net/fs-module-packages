//! Rows of the read deadline: a connection that says nothing is closed after the deadline (the client sees the end of the stream), so
//! its slot comes back.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

mod support;

use std::io::Read as _;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fs_door_client::{DoorClient, Verified};
use fs_door_service::DoorKey;
use fs_os_unix_peer::BootClock;
use fs_package_core_service::handler::ServiceHandler;
use fs_package_core_service::record::{InstalledFacts, RecordPort, RecordRefused};
use fs_package_core_service::serve_connection;
use fs_package_core_service::slots::Slots;
use support::{Fixed, HOST, installer, offer_of, tar_of};

struct NoRecord;

impl RecordPort for NoRecord {
    fn installed(&self, _: &Verified, _: &InstalledFacts<'_>) -> Result<(), RecordRefused> {
        Ok(())
    }
}

#[test]
fn a_silent_connection_is_closed_after_the_deadline_and_gives_its_slot_back() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let bytes = tar_of(&[]);
    let source = Fixed {
        offer: offer_of("none", None, &bytes, None),
        bytes,
    };
    let handler = ServiceHandler::new(installer(source, dir.path()), Box::new(NoRecord));
    let keys = dir.path().join("door");
    std::fs::create_dir(&keys).unwrap();
    std::fs::set_permissions(&keys, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    DoorKey::create(&keys).unwrap();
    let door = DoorClient::new(
        DoorKey::load(&keys).unwrap().public(),
        HOST,
        Arc::new(BootClock),
    );
    let slots = Slots::new(1);
    let slot = slots.take().expect("the one slot");
    let (server_end, mut client) = UnixStream::pair().unwrap();
    let started = Instant::now();
    let served = std::thread::spawn(move || {
        let _slot = slot;
        serve_connection(server_end, &handler, &door, Duration::from_millis(200));
    });
    // the client says nothing: the service ends the connection by itself, the client reads the end of the stream
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    // whatever the service says first (a greeting), it ends by closing: the client reads to the end of the stream
    let mut buffer = [0_u8; 64];
    let ended = loop {
        match client.read(&mut buffer) {
            Ok(0) => break true,
            Ok(_) => {}
            Err(_) => break false,
        }
    };
    assert!(ended, "closed by the service");
    served.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(slots.take().is_some(), "the slot is back");
}
