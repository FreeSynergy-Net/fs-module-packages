//! Pattern: Strategy – how the bytes behind ONE address are got. The module has no network of its own: the objects
//! for `https` and `file` are adapters that are handed in.

use std::io::Write;

use fs_kernel_catalogs::registry::Keyed;

/// Pattern: Strategy – gets the bytes behind ONE address; [`Keyed::key`] is the scheme it serves (`https`, `file`).
pub trait Fetch: Keyed + Send + Sync {
    /// Writes what is behind `url` into `into`, in pieces. `into` refuses more than `limit` bytes and a stop the
    /// person asked for: such a write error ends the fetch. [`Watch::cancelled`] is asked while waiting; progress
    /// is reported by the module from what is written, never by the object.
    ///
    /// # Errors
    /// [`FetchError`]; whatever was written is thrown away by the caller.
    fn fetch(
        &self,
        url: &str,
        limit: u64,
        into: &mut dyn Write,
        watch: &dyn Watch,
    ) -> Result<(), FetchError>;
}

/// Pattern: Observer – how far the download is, and whether the person said stop.
pub trait Watch: Send + Sync {
    /// `done` of `total` bytes of the file are here (the signature file is not reported).
    fn progress(&self, done: u64, total: u64);
    /// True once the person said stop. Nothing on the machine has changed yet, so stopping is always safe.
    fn cancelled(&self) -> bool;
}

/// Why an address gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FetchError {
    /// The person said stop.
    Cancelled,
    /// Anything else (not reachable, refused, a write that failed); first error line.
    Failed(String),
}
