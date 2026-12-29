//! Pattern: Adapter – the answers of the word as `fs-command-answer/1` bodies.

use fs_connection_local::Answer;
use fs_core_command::{AnswerValue, CodeWord, CommandAnswer, Refusal, RefusalCode, encode_answer};
use fs_core_value::BasicType;

/// The refusal code of a call from any seat but the workflow host's.
pub const NOT_YOUR_SEAT: &str = "not-your-seat";

/// The refusal code of a call that is not exactly the word without parameters.
pub const BAD_CALL: &str = "bad-call";

/// The plain answer: the word was heard.
pub fn accepted() -> Answer {
    AnswerValue::new(BasicType::Text, "accepted")
        .map_or(Answer::Refused("answer-unmade"), |value| {
            body(&CommandAnswer::Output(value))
        })
}

/// A refusal with a door-style code.
pub fn refused(code: &'static str) -> Answer {
    CodeWord::parse(code).map_or(Answer::Refused("answer-unmade"), |word| {
        body(&CommandAnswer::Refused(Refusal {
            code: RefusalCode::Door(word),
            detail: None,
        }))
    })
}

fn body(answer: &CommandAnswer) -> Answer {
    encode_answer(answer).map_or(Answer::Refused("answer-unmade"), Answer::Body)
}
