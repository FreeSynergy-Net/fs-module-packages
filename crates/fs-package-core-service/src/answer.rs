//! Pattern: Adapter – the answers of the word as `fs-command-answer/1` bodies, and the one hello answer of the module contract.

use capnp::message::Builder;
use fs_core_command::{AnswerValue, CodeWord, CommandAnswer, Refusal, RefusalCode, encode_answer};
use fs_core_connector::Answer;
use fs_core_contract::module_capnp::module::hello_results;
use fs_core_contract::{LEVEL, encode_answer as wire_answer};
use fs_core_value::BasicType;

/// Who the service says it is in its hello.
pub const PROVIDER: &str = "fs-package-core-service";

/// The plain answer: the package was installed, as `installed <package> <version>`; when the install went by a plan, the plan was
/// written, as `planned <package> <version> plan <id>`.
#[must_use]
pub fn installed(package: &str, version: &str, plan: Option<&str>) -> Answer {
    let text = plan.map_or_else(
        || format!("installed {package} {version}"),
        |id| format!("planned {package} {version} plan {id}"),
    );
    AnswerValue::new(BasicType::Text, &text)
        .map_or(unmade(), |value| body(&CommandAnswer::Output(value)))
}

/// A refusal with a door-style code and a detail for people.
#[must_use]
pub fn refused(code: &str, detail: Option<&str>) -> Answer {
    CodeWord::parse(code).map_or(unmade(), |word| {
        body(&CommandAnswer::Refused(Refusal {
            code: RefusalCode::Door(word),
            detail: detail.map(str::to_owned),
        }))
    })
}

/// The answer of the module contract's `hello`: the level and the provider.
#[must_use]
pub fn hello() -> Answer {
    let mut message = Builder::new_default();
    {
        let mut root = message.init_root::<hello_results::Builder<'_>>();
        root.set_level(LEVEL);
        root.set_provider(PROVIDER);
    }
    let mut bytes = Vec::new();
    if capnp::serialize::write_message(&mut bytes, &message).is_err() {
        return unmade();
    }
    Answer::Body(wire_answer(fs_core_contract::Answer::Ok(&bytes)))
}

const fn unmade() -> Answer {
    Answer::Refused("answer-unmade")
}

fn body(answer: &CommandAnswer) -> Answer {
    encode_answer(answer).map_or(unmade(), Answer::Body)
}
