//! Pattern: Specification – the one call this service takes as a command: an act on `package.install` with exactly the parameter
//! `offer`. Anything else is not the word.

use fs_core_command::{Command, Mode, Param, Target};

/// The module whose word this is.
pub const MODULE: &str = "package";

/// The word.
pub const WORD: &str = "install";

/// The parameter: the name of the offer.
pub const PARAM: &str = "offer";

/// The offer a command asks to install; `None` when the command is not exactly the word with exactly the one parameter.
#[must_use]
pub fn offer_of(command: &Command) -> Option<&str> {
    let Target::Word { module, word } = command.target() else {
        return None;
    };
    if command.mode() != Mode::Act || module.to_string() != MODULE || word.to_string() != WORD {
        return None;
    }
    match command.params() {
        [(name, Param::Text(value))] if name.to_string() == PARAM => Some(value.as_str()),
        _ => None,
    }
}
