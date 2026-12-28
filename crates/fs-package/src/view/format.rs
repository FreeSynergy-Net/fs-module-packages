//! Pattern: Value object (Newtype) – the format WORD of a file the offer names (`rpm`, `deb`, `own-files`): what the catalog writes per file
//! (`fs:format`). The media type and the ending of the staged file are NOT typed here a second time: both are read from the format
//! directory (the sheet of the format package) by this word, so one fact has one writer.

use fs_core_value::check_kebab;

use super::ViewError;

/// A format word: a kebab word of the core (`fs_core_value::check_kebab`), so `rpm`, `deb`, `own-files`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Format(String);

impl Format {
    /// A format word.
    ///
    /// # Errors
    /// [`ViewError::Format`] when the text is not a kebab word.
    pub fn new(text: &str) -> Result<Self, ViewError> {
        let text = text.trim();
        check_kebab(text).map_err(|_| ViewError::Format)?;
        Ok(Self(text.to_owned()))
    }

    /// The word.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
