//! Pattern: Specification – the one call this word takes: an act on `packages.workflow-ready` with no parameters.

use fs_core_command::{Command, Mode, Target};

/// The module whose word this is.
pub const MODULE: &str = "packages";

/// The word.
pub const WORD: &str = "workflow-ready";

/// Whether `command` is exactly the word: mode act, target the word of the module, and no parameter at all (the word carries no
/// data, so any parameter is a call this word does not know).
#[must_use]
pub fn is_ready(command: &Command) -> bool {
    let Target::Word { module, word } = command.target() else {
        return false;
    };
    command.mode() == Mode::Act
        && module.to_string() == MODULE
        && word.to_string() == WORD
        && command.params().is_empty()
}
