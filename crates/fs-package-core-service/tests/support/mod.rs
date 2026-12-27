//! The rig of the rows: a real door minter, a real door client behind `serve_host`, and the real handler of the service over an
//! installer with a fixed offer, on the host's side of one real connection.
//!
//! Pattern: Test Fixture (one call path for every row).

#![cfg(unix)]
#![allow(dead_code)]

mod seats;
mod source;

pub use source::{Fixed, offer_of, tar_of};

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use fs_core_command::{
    Command, CommandAnswer, Mode, Param, ParamName, Target, decode_answer, encode,
};
use fs_core_connector::{
    Accepted, Audit, Client, ConnectionFacts, Signed, accept, frame::FrameError,
};
use fs_core_contract::names::HostName;
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_client::{DoorClient, serve_host};
use fs_core_door_service::{DoorKey, MintRequest, Minter};
use fs_core_os::{BootClock, local_link};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, Reference};
use fs_package::view::Target as MachineTarget;
use fs_package::{Gates, Kinds, Machine};
use fs_package_core_service::handler::ServiceHandler;
use fs_package_core_service::installer::Installer;
use fs_package_core_service::own_files::OwnFilesTarget;
use fs_package_core_service::record::RecordPort;
use fs_package_core_service::signatures::{AcceptAll, gate_verifiers};
use seats::RecordGuard;

/// The name of this host as the audience of the stamps.
pub const HOST: &str = "host-package";

/// The word `package.install`, with `params`.
pub fn word(params: &[(&str, &str)]) -> Vec<u8> {
    let params = params
        .iter()
        .map(|(n, v)| (ParamName::parse(n).unwrap(), Param::Text((*v).to_owned())))
        .collect();
    let target = Target::Word {
        module: ModuleName::parse("package").unwrap(),
        word: CommandWord::parse("install").unwrap(),
    };
    encode(&Command::new(Mode::Act, target, params).unwrap()).unwrap()
}

struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _: &ConnectionFacts, _: &dyn std::fmt::Debug) {}
    fn declined(&self, _: &ConnectionFacts, _: &str) {}
    fn dropped(&self, _: &ConnectionFacts, _: &FrameError) {}
}

/// Whether the host's door client hears the door's epoch (without it, writes stay closed).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Epoch {
    Heard,
    NotHeard,
}

/// A person, who has no seat: the only caller of the word today.
fn person_ask(peer: PeerFacts, connection: ConnectionId) -> MintRequest {
    let person = Reference::parse("person:a").unwrap();
    MintRequest {
        caller: person,
        acting: Acting::Person,
        seat: None,
        delegated: None,
        audience: HostName::parse(HOST).unwrap(),
        audiences: Vec::new(),
        home: None,
        principal: None,
        peer,
        connection,
    }
}

/// The installer of a row: the gates of the own-files kind, `source` as the offers, the accept-all signature, own-files below `tree`.
pub fn installer(source: Fixed, tree: &Path) -> Installer {
    let gates = Gates::standard(Kinds::new(["program"], ["server"]), gate_verifiers()).unwrap();
    let machine = Machine::new(vec![
        MachineTarget::parse("linux-gnu+x86_64+tar-gz").unwrap(),
    ]);
    Installer::new(
        gates,
        machine,
        Box::new(source),
        Arc::new(AcceptAll),
        Box::new(OwnFilesTarget::below(tree).unwrap()),
    )
}

/// What one connection saw: the answer of each call (`None` = the connector's one refusal or a broken reply) and the handler after it.
pub struct Seen {
    pub answers: Vec<Option<CommandAnswer>>,
    pub raw: Vec<Option<Vec<u8>>>,
    pub handler: Arc<ServiceHandler>,
    /// The call of the same person again (the stamp of the exchange, verified once more after it): to ask the keeper of the record as them.
    pub again: Option<fs_core_door_client::Verified>,
}

/// One real connection: the person gets a stamp from the door (`stamped` false: none is sent) and sends `bodies` in order.
pub fn exchange(
    installer: Installer,
    records: Box<dyn RecordPort>,
    epoch: Epoch,
    stamped: bool,
    bodies: &[Vec<u8>],
) -> Seen {
    exchange_with(installer, records, None, epoch, stamped, bodies)
}

/// The same, with the report path of the helper when `helper` is given.
pub fn exchange_with(
    installer: Installer,
    records: Box<dyn RecordPort>,
    helper: Option<fs_package_core_service::helper::HelperFinish>,
    epoch: Epoch,
    stamped: bool,
    bodies: &[Vec<u8>],
) -> Seen {
    let dir = tempfile::Builder::new()
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let minter = Minter::new(
        DoorKey::create(dir.path()).unwrap(),
        Arc::new(BootClock),
        Duration::from_secs(300),
        3,
    )
    .unwrap();
    let door = Arc::new(DoorClient::new(
        DoorKey::load(dir.path()).unwrap().public(),
        HOST,
        Arc::new(BootClock),
    ));
    if epoch == Epoch::Heard {
        door.hear_epoch(&minter.announce_epoch().unwrap()).unwrap();
    }
    let handler = ServiceHandler::new(installer, records);
    let handler = Arc::new(match helper {
        Some(helper) => handler.with_helper(helper),
        None => handler,
    });
    let shared = Arc::clone(&handler);
    let (mine, theirs) = UnixStream::pair().unwrap();
    let accepted: Accepted = accept(&local_link(mine.try_clone().unwrap())).unwrap();
    let hearing = Arc::clone(&door);
    let server = std::thread::spawn(move || {
        let mut stream = mine;
        let _ = serve_host(&mut stream, &accepted, &hearing, shared.as_ref(), &Quiet);
    });
    let mut client = Client::connect(theirs).unwrap();
    let stamp: Option<Signed> = stamped.then(|| {
        minter
            .mint(
                &person_ask(accepted.facts().peer, client.connection()),
                &RecordGuard,
            )
            .unwrap()
    });
    let raw: Vec<Option<Vec<u8>>> = bodies
        .iter()
        .map(|body| client.call(stamp.clone(), body.clone()).ok())
        .collect();
    let connection = client.connection();
    drop(client);
    server.join().unwrap();
    let again = stamp.as_ref().map(|signed| {
        let facts = ConnectionFacts {
            connection,
            peer: accepted.facts().peer,
        };
        door.verify(&facts, Some(signed)).unwrap()
    });
    let answers = raw
        .iter()
        .map(|reply| reply.as_deref().and_then(|bytes| decode_answer(bytes).ok()))
        .collect();
    Seen {
        answers,
        raw,
        handler,
        again,
    }
}

/// The refusal code of an answer, or what it was instead.
pub fn code(answer: Option<&CommandAnswer>) -> String {
    match answer {
        Some(CommandAnswer::Refused(refusal)) => refusal.code.as_text(),
        other => format!("not a refusal: {other:?}"),
    }
}

/// The text of the plain answer, if the answer is one.
pub fn output(answer: Option<&CommandAnswer>) -> Option<String> {
    match answer {
        Some(CommandAnswer::Output(value)) => Some(value.text().to_owned()),
        _ => None,
    }
}
