//! Pattern: State (typestate) – the second step: an [`Admitted`] becomes a [`Downloaded`]. Deviation: no State trait,
//! the order of the steps is fixed; only the ways of fetching are Strategy objects.
//!
//! Moved from the engine of `fs-packages` (`download_controlled`); new: the catalog's size and the module's maximum
//! are limits that this step enforces itself, and the file goes to a private temporary file instead of memory.

use std::io::{self, Write};
use std::path::Path;

use fs_kernel_catalogs::registry::Registry;
use tempfile::NamedTempFile;

use crate::{Admitted, Fetch, FetchError, Reason, Stop, Watch};

/// The numbers a download is bounded by. Data: a profile may name others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadLimits {
    /// Largest file that is downloaded at all, whatever size the catalog names.
    pub file: u64,
    /// Largest detached signature file.
    pub signature: u64,
}

impl Default for DownloadLimits {
    fn default() -> Self {
        Self {
            file: 512 * 1024 * 1024,
            signature: 64 * 1024,
        }
    }
}

/// What the download step works with.
#[derive(Clone, Copy)]
pub struct Downloader<'a> {
    /// The ways of fetching, by scheme.
    pub fetch: &'a Registry<dyn Fetch>,
    /// The folder of the temporary files (the composition root names it).
    pub folder: &'a Path,
    /// The limits.
    pub limits: DownloadLimits,
}

/// A file of an [`Admitted`] that is here, NOT checked. Its temporary file is private and goes when this is dropped.
#[derive(Debug)]
#[must_use = "a download that is not checked installs nothing"]
pub struct Downloaded<'o> {
    pub(crate) admitted: Admitted<'o>,
    pub(crate) file: NamedTempFile,
    pub(crate) signature: Option<Vec<u8>>,
}

impl Downloader<'_> {
    /// Downloads the file the gates chose, from its mirrors that are offered, and the detached signature if the
    /// catalog names an address for one (without one the verifier decides, and says "missing" for a detached kind).
    ///
    /// # Errors
    /// `too-large` (before any byte is asked for), `no-mirror`, `size-mismatch`, `fetch-failed`,
    /// `signature-unfetched`, `no-temp-file`, `cancelled`. Nothing stays behind.
    pub fn download<'o>(
        &self,
        admitted: Admitted<'o>,
        watch: &dyn Watch,
    ) -> Result<Downloaded<'o>, Stop> {
        let artifact = admitted.artifact();
        let size = artifact.size;
        if size > self.limits.file {
            return Err(Reason::new("too-large"));
        }
        let mirrors = artifact
            .mirrors
            .iter()
            .filter(|m| m.state.offered())
            .filter_map(|m| Some((self.fetcher(&m.url)?, m.url.as_str())));
        // All mirrors hold the same bytes: one that fails gives way to the next, a stop ends everything.
        let mut last = Reason::new("no-mirror");
        let mut file = None;
        for (fetch, url) in mirrors {
            let mut temp = tempfile::Builder::new()
                .prefix("fs-package-")
                .tempfile_in(self.folder)
                .map_err(|e| Reason::new("no-temp-file").with(&e.to_string()))?;
            let shown = |done| watch.progress(done, size);
            match get(fetch, url, size, temp.as_file_mut(), watch, &shown) {
                Ok(got) if got == size => {
                    file = Some(temp);
                    break;
                }
                Ok(_) => last = Reason::new("size-mismatch"),
                Err(FetchError::Cancelled) => return Err(Reason::new("cancelled")),
                Err(FetchError::Failed(why)) => last = Reason::new("fetch-failed").with(&why),
            }
        }
        let Some(file) = file else { return Err(last) };
        let address = artifact.signature.as_ref().and_then(|s| s.url.as_deref());
        let signature = address.map(|url| self.signature(url, watch)).transpose()?;
        Ok(Downloaded {
            admitted,
            file,
            signature,
        })
    }

    /// The detached signature, in memory, within its own small limit.
    fn signature(&self, url: &str, watch: &dyn Watch) -> Result<Vec<u8>, Stop> {
        let refused = |why: &str| Reason::new("signature-unfetched").with(why);
        let fetch = self.fetcher(url).ok_or_else(|| refused("no address"))?;
        let mut bytes = Vec::new();
        match get(
            fetch,
            url,
            self.limits.signature,
            &mut bytes,
            watch,
            &|_| {},
        ) {
            Ok(_) => Ok(bytes),
            Err(FetchError::Cancelled) => Err(Reason::new("cancelled")),
            Err(FetchError::Failed(why)) => Err(refused(&why)),
        }
    }

    /// The object for the scheme of `url`; `None` for an address without a scheme or with an unknown one.
    fn fetcher(&self, url: &str) -> Option<&dyn Fetch> {
        let (scheme, rest) = url.split_once("://")?;
        if rest.is_empty() {
            return None;
        }
        self.fetch.get(scheme)
    }
}

/// One address into `sink`, never more than `limit` bytes. Answers how many bytes came.
fn get(
    fetch: &dyn Fetch,
    url: &str,
    limit: u64,
    sink: &mut dyn Write,
    watch: &dyn Watch,
    shown: &dyn Fn(u64),
) -> Result<u64, FetchError> {
    if watch.cancelled() {
        return Err(FetchError::Cancelled);
    }
    let mut capped = Capped {
        sink,
        limit,
        done: 0,
        broken: None,
        watch,
        shown,
    };
    let answer = fetch.fetch(url, limit, &mut capped, watch);
    // What the writer saw counts, not what the object says: it may have swallowed a refused write.
    if watch.cancelled() {
        return Err(FetchError::Cancelled);
    }
    if let Some(why) = capped.broken {
        return Err(FetchError::Failed(why.to_owned()));
    }
    answer?;
    capped
        .sink
        .flush()
        .map_err(|e| FetchError::Failed(e.to_string()))?;
    Ok(capped.done)
}

/// Pattern: Decorator – a writer that holds the limit and the stop, whatever the fetch object does.
struct Capped<'a> {
    sink: &'a mut dyn Write,
    limit: u64,
    done: u64,
    broken: Option<&'static str>,
    watch: &'a dyn Watch,
    shown: &'a dyn Fn(u64),
}

impl Write for Capped<'_> {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        if self.watch.cancelled() {
            return Err(self.refuse("cancelled"));
        }
        if self.broken.is_some() || piece.len() as u64 > self.limit - self.done {
            return Err(self.refuse("more bytes than allowed"));
        }
        if let Err(e) = self.sink.write_all(piece) {
            self.broken = Some("the bytes could not be written");
            return Err(e);
        }
        self.done += piece.len() as u64;
        (self.shown)(self.done);
        Ok(piece.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.sink.flush()
    }
}

impl Capped<'_> {
    fn refuse(&mut self, why: &'static str) -> io::Error {
        self.broken.get_or_insert(why);
        io::Error::other(why)
    }
}
