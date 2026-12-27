//! The rig of the rows: a real door minter, a real door client behind `serve_host`, and the package host's reconcile in the pretended
//! world of the programs kit, on the host's side of one real connection.
//!
//! Pattern: Test Fixture (one call path, the same for the real handler and every mutant).

#![cfg(unix)]
#![allow(dead_code)]

mod door;
pub mod mutants;
mod seats;

pub use door::{Caller, Clock, HOST};

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_core_command::{
    AnswerValue, Command, CommandAnswer, Mode, Param, ParamName, Target, decode_answer, encode,
};
use fs_core_connector::{Accepted, Answer, Client, Handler, accept};
use fs_core_contract::names::ParticipantName;
use fs_core_door_client::{DoorClient, Verified, serve_host};
use fs_core_door_service::{DoorKey, Minter};
use fs_core_os::local_link;
use fs_core_value::{BasicType, CheckedName as _, CommandWord, ModuleName};
use fs_module_packages_programs::kit::World;
use fs_module_packages_programs::{ParentCall, Reconcile, Word};

use door::Quiet;
use mutants::Subject;

/// The seat record of the workflow host names this seat (data of the test, handed to the handler).
pub const WORKFLOW_HOST_SEAT: &str = "workflow-host";

/// The word, with `params`.
pub fn ready(params: &[(&str, &str)]) -> Vec<u8> {
    word("packages", "workflow-ready", params)
}

/// Any word of any module.
pub fn word(module: &str, name: &str, params: &[(&str, &str)]) -> Vec<u8> {
    let params = params
        .iter()
        .map(|(n, v)| (ParamName::parse(n).unwrap(), Param::Text((*v).to_owned())))
        .collect();
    let target = Target::Word {
        module: ModuleName::parse(module).unwrap(),
        word: CommandWord::parse(name).unwrap(),
    };
    encode(&Command::new(Mode::Act, target, params).unwrap()).unwrap()
}

fn private_folder(root: &Path) -> tempfile::TempDir {
    let dir = tempfile::Builder::new().tempdir_in(root).unwrap();
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    dir
}

/// What one exchange saw: the answer of each call (`None` = the connector's one refusal or a broken reply) and the syncs sent.
pub struct Seen {
    pub answers: Vec<Option<CommandAnswer>>,
    pub syncs: usize,
}

/// One real connection: `caller` gets one stamp from the door for it and sends `bodies` in order; the host side runs `serve` over the
/// accepted connection and the host's door client. Returns the answer of each call and what `serve` returned.
fn rig<R: Send + 'static>(
    caller: Caller,
    bodies: &[Vec<u8>],
    serve: impl FnOnce(UnixStream, Accepted, DoorClient) -> R + Send + 'static,
) -> (Vec<Option<CommandAnswer>>, R) {
    let dir = private_folder(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let minter = Minter::new(
        DoorKey::create(dir.path()).unwrap(),
        Arc::new(Clock),
        Duration::from_secs(300),
        3,
    )
    .unwrap();
    let door = DoorClient::new(
        DoorKey::load(dir.path()).unwrap().public(),
        HOST,
        Arc::new(Clock),
    );
    if caller.hears() {
        door.hear_epoch(&minter.announce_epoch().unwrap()).unwrap();
    }
    let (mine, theirs) = UnixStream::pair().unwrap();
    let accepted = accept(&local_link(mine.try_clone().unwrap())).unwrap();
    let server = std::thread::spawn(move || serve(mine, accepted, door));
    let mut client = Client::connect(theirs).unwrap();
    let stamp = door::stamp(&minter, caller, accepted.facts().peer, client.connection());
    let answers = bodies
        .iter()
        .map(|body| {
            client
                .call(Some(stamp.clone()), body.clone())
                .ok()
                .and_then(|reply| decode_answer(&reply).ok())
        })
        .collect();
    drop(client);
    (answers, server.join().unwrap())
}

/// One real connection served by the handler `subject` builds over the reconcile of a fresh pretended world; the package host counts the
/// syncs it sent.
pub fn exchange(subject: &'static dyn Subject, caller: Caller, bodies: &[Vec<u8>]) -> Seen {
    let (answers, syncs) = rig(caller, bodies, move |mut stream, accepted, door| {
        let world = World::default();
        let seat = ParticipantName::parse(WORKFLOW_HOST_SEAT).unwrap();
        let handler = subject.handler(seat, Reconcile::new(world.ports()));
        let _ = serve_host(&mut stream, &accepted, &door, handler.as_ref(), &Quiet);
        drop(handler);
        world
            .log
            .asked()
            .iter()
            .filter(|asked| asked.word == Word::Sync)
            .count()
    });
    Seen { answers, syncs }
}

/// The handler that keeps the parent the package host makes of every verified call it serves .
struct Keeps(Arc<Mutex<Vec<ParentCall>>>);

impl Handler<Verified> for Keeps {
    fn handle(&self, call: &Verified, _body: &[u8]) -> Answer {
        self.0.lock().unwrap().push(ParentCall::of(call));
        Answer::Refused("kept")
    }
}

/// The parents the package host makes of the calls `caller` sends over one real connection (one call).
pub fn parents_made(caller: Caller) -> Vec<ParentCall> {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let served = Arc::clone(&kept);
    let _ = rig(caller, &[ready(&[])], move |mut stream, accepted, door| {
        let handler = Keeps(served);
        let _ = serve_host(&mut stream, &accepted, &door, &handler, &Quiet);
    });
    kept.lock().unwrap().clone()
}

/// The refusal code of an answer, or what it was instead.
pub fn code(answer: Option<&CommandAnswer>) -> String {
    match answer {
        Some(CommandAnswer::Refused(refusal)) => refusal.code.as_text(),
        other => format!("not a refusal: {other:?}"),
    }
}

/// Whether an answer is the plain `accepted`.
pub fn is_accepted(answer: Option<&CommandAnswer>) -> bool {
    let plain = AnswerValue::new(BasicType::Text, "accepted").unwrap();
    answer == Some(&CommandAnswer::Output(plain))
}
