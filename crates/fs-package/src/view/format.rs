//! Pattern: Value object (Newtype) – the format WORD of a file the offer names (`rpm`, `deb`, `own-files`): what the catalog writes per file
//! (`fs:format`). The media type and the ending of the staged file are NOT typed here a second time: both are read from the format
//! directory (the sheet of the format package) by this word, so one fact has one writer.

use super::ViewError;

/// The longest word taken.
const MAX: usize = 64;

/// A format word: lower case letters, digits and `-`, starting with a letter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Format(String);

impl Format {
    /// A format word.
    ///
    /// # Errors
    /// [`ViewError::Format`] when the text is not a plain lower-case word.
    pub fn new(text: &str) -> Result<Self, ViewError> {
        let text = text.trim();
        let ok = !text.is_empty()
            && text.len() <= MAX
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(ViewError::Format)
        }
    }

    /// The word.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
