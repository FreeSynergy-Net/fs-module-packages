//! Pattern: Port – where the files of one plan go: the staged file, the signature and the plan, each named by what it is.

/// The files of one plan, as bytes with their names.
#[derive(Clone, Copy, Debug)]
pub struct PlanSet<'a> {
    /// The id of the plan (64 lowercase hex digits): the name of `<id>.toml` and `<id>.sig`.
    pub id_hex: &'a str,
    /// The name of the staged file.
    pub staged_name: &'a str,
    /// The staged bytes, as the door verified them.
    pub staged: &'a [u8],
    /// The plan bytes, exactly as rendered.
    pub plan: &'a [u8],
    /// The detached signature over exactly the plan bytes.
    pub signature: &'a [u8],
}

/// The files could not be written: nothing of this set stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotWritten {
    /// The closed code word (`folder-untrusted`, `folder-not-private`, `folder-not-made`, `file-exists`, `file-not-written`).
    pub code: &'static str,
}

/// The place of the plans of one person.
pub trait PlanFiles: Send + Sync {
    /// Writes the three files, each create-new; on any failure the files this call made are removed again.
    ///
    /// # Errors
    /// [`NotWritten`].
    fn put(&self, set: &PlanSet<'_>) -> Result<(), NotWritten>;
}
