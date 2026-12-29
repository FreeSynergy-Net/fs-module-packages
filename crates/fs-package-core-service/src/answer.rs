//! Pattern: Adapter – the answers of the word as `fs-command-answer/1` bodies, and the one hello answer of the module contract.

use fs_connection_local::Answer;
use fs_connection_local_contract::{LEVEL, hello_answer};
use fs_core_command::{AnswerValue, CodeWord, CommandAnswer, Refusal, RefusalCode, encode_answer};
use fs_core_value::BasicType;

/// Who the service says it is in its hello.
pub const PROVIDER: &str = "fs-package-core-service";

/// The plain answer: the package was installed, as `installed <package> <version>`.
#[must_use]
pub fn installed(package: &str, version: &str) -> Answer {
    text_answer(&format!("installed {package} {version}"))
}

/// The plain answer of an install by plan: only the plan was written (the helper installs from it), as
/// `planned <package> <version> plan <id>`.
#[must_use]
pub fn planned(package: &str, version: &str, plan: &str) -> Answer {
    text_answer(&format!("planned {package} {version} plan {plan}"))
}

fn text_answer(text: &str) -> Answer {
    AnswerValue::new(BasicType::Text, text)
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

/// The answer of the module contract's `hello`: the level and the provider, written by the contract's one writer.
#[must_use]
pub fn hello() -> Answer {
    Answer::Body(hello_answer(LEVEL, PROVIDER))
}

const fn unmade() -> Answer {
    Answer::Refused("answer-unmade")
}

fn body(answer: &CommandAnswer) -> Answer {
    encode_answer(answer).map_or(unmade(), Answer::Body)
}
