//! Pattern: Value object – what one gate says, and why, as a text key with checked arguments.

/// Most arguments a reason carries.
const MAX_ARGS: usize = 4;
/// Most characters of one argument.
const MAX_ARG: usize = 128;

/// Why something is refused: a text key (never prose) and the values the text names. The values may come from a
/// catalog file, so they are checked here: no control or direction characters, bounded in number and length.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reason {
    code: &'static str,
    args: Vec<String>,
}

impl Reason {
    /// A reason by its key (lower case, digits, `-`). A key spelled otherwise becomes `reason-unreadable`:
    /// the refusal stays, only its text is lost.
    #[must_use]
    pub fn new(code: &'static str) -> Self {
        let plain = !code.is_empty()
            && code.len() <= 64
            && code
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        Self {
            code: if plain { code } else { "reason-unreadable" },
            args: Vec::new(),
        }
    }

    /// With one more value. Values beyond the fourth are dropped.
    #[must_use]
    pub fn with(mut self, arg: &str) -> Self {
        if self.args.len() < MAX_ARGS {
            self.args
                .push(arg.chars().filter(|c| shown(*c)).take(MAX_ARG).collect());
        }
        self
    }

    /// The text key.
    #[must_use]
    pub fn code(&self) -> &'static str {
        self.code
    }

    /// The values of the text.
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }
}

/// False for control characters and for the invisible characters that reorder or hide text.
fn shown(c: char) -> bool {
    !(c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}'))
}

/// What one gate says. Matched in ONE place: the fold of [`Gates`](crate::Gates).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ruling {
    /// This gate has nothing against it.
    Pass,
    /// Not installed, for this reason.
    Refuse(Reason),
    /// The gate could not check. Counts as a refusal and is shown as "could not be checked".
    CannotDecide(Reason),
}
