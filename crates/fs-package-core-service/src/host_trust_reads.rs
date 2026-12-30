//! Pattern: Adapter – the object host as the source of the trust records: `list` of the kind `TrustedKey` page by page and `get` of
//! one `ReleaseKey` by id, both with the stamp of the verified caller and nothing else. Read only: no word here writes.
//!
//! The adapter has no fake in it and does not depend on the feature `dev-fakes`: it takes any [`ObjectHost`] that serves the two
//! kinds. How a host is opened is the business of the composition root.

use std::sync::Arc;

use fs_core_objects_host::ObjectHost;
use fs_core_value::ObjectId;
use fs_door_client::Verified;
use tokio::runtime::Runtime;

use crate::object_trusted_keys::{
    KEY_KIND, ReadFailed, RecordFields, TRUST_KIND, TrustRecordReads,
};

/// The most records of a page (the host cuts it to its own ceiling).
const PAGE: usize = 100;
/// The most pages read: a trust set is small, a longer one is refused rather than read without end.
const MAX_PAGES: usize = 16;

/// The trust reads over an object host.
///
/// Every read drives the host with `Runtime::block_on`: call it only from a plain thread, NEVER from inside a task of a tokio runtime
/// (that panics); a caller inside a task moves the read to `spawn_blocking` first.
pub struct HostTrustReads {
    host: Arc<ObjectHost>,
    runtime: Arc<Runtime>,
}

impl HostTrustReads {
    /// Reads over `host`, driven by `runtime` (the runtime the host was opened in).
    #[must_use]
    pub const fn new(host: Arc<ObjectHost>, runtime: Arc<Runtime>) -> Self {
        Self { host, runtime }
    }
}

fn failed(no: &fs_core_objects_host::Refusal) -> ReadFailed {
    ReadFailed {
        code: no.code().to_owned(),
    }
}

impl TrustRecordReads for HostTrustReads {
    fn trust_records(&self, call: &Verified) -> Result<Vec<RecordFields>, ReadFailed> {
        self.runtime.block_on(async {
            let mut records = Vec::new();
            let mut after = None;
            for _ in 0..MAX_PAGES {
                let page = self
                    .host
                    .list(TRUST_KIND, call, after.as_ref(), PAGE)
                    .await
                    .map_err(|no| failed(&no))?;
                records.extend(page.records.into_iter().map(|row| row.values));
                match page.next {
                    None => return Ok(records),
                    next => after = next,
                }
            }
            Err(ReadFailed {
                code: "too-many-trust-records".to_owned(),
            })
        })
    }

    fn key_text(&self, call: &Verified, reference: &str) -> Result<String, ReadFailed> {
        let id: ObjectId = reference.parse().map_err(|_| ReadFailed {
            code: "reference-invalid".to_owned(),
        })?;
        let row = self
            .runtime
            .block_on(self.host.get(KEY_KIND, id, call))
            .map_err(|no| failed(&no))?;
        row.values
            .into_iter()
            .find(|(name, _)| name == "key")
            .map(|(_, text)| text)
            .ok_or_else(|| ReadFailed {
                code: "key-missing".to_owned(),
            })
    }
}
