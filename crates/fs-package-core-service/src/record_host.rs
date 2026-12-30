//! Pattern: Composition root (dev) – an object host IN this process over an in-memory store, serving the kinds of the packages sheet.
//!
//! FAKE, named: no socket and no door stand in front of this host (the real host runs as its own process behind the door; the service will
//! reach it as a client when that exists), and the store is memory (gone with the process). The sheet is a copy of the sheet of the
//! packages module (`module/kinds.toml`, its first two keys the format and the role of the file format).

use std::sync::Arc;

use fs_core_objects_host::{KindData, ObjectHost};
use fs_core_objects_store::Store;
use fs_format_fsp::{ModuleSheet, PolicyRule};

use crate::host_records::HostRecords;

/// The sheet of the packages kinds.
pub const SHEET: &str = include_str!("../module/kinds.toml");

/// Why the dev host could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRefused(pub String);

/// The time in milliseconds since 1970.
#[must_use]
pub fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// A host over `store_path` (`":memory:"` or a file) that serves the kinds of the sheet `sheet`.
///
/// # Errors
/// [`HostRefused`] naming the part that refused: the sheet, the store or the registration of the module.
pub async fn open_host(store_path: &str, sheet: &str) -> Result<Arc<ObjectHost>, HostRefused> {
    let no = |part: &str, why: String| HostRefused(format!("{part}: {why}"));
    let sheet = fs_format_fsp::parse_module(sheet).map_err(|e| no("sheet", format!("{e:?}")))?;
    let now = system_millis();
    let store = Store::open(store_path, now)
        .await
        .map_err(|e| no("store", format!("{e:?}")))?;
    let host = ObjectHost::new(store, Vec::<KindData>::new())
        .map_err(|e| no("host", e.code().to_owned()))?;
    host.register_module(
        &sheet.module.to_string(),
        &sheet.kinds,
        &[],
        &absent_of(&sheet),
        now,
    )
    .await
    .map_err(|e| no("module", e.code().to_owned()))?;
    Ok(Arc::new(host))
}

/// The word policy `absent` of the sheet as the (kind, function) pairs the host takes: the sheet names a kind by its key, the host by
/// its name. A key that names no kind is passed on as it is, so the host refuses it (`absent-unknown`) and nothing is dropped.
fn absent_of(sheet: &ModuleSheet) -> Vec<(&str, &str)> {
    sheet
        .policies
        .iter()
        .filter_map(|policy| match &policy.rule {
            PolicyRule::Absent { word, .. } => Some((
                sheet
                    .kinds
                    .iter()
                    .find(|kind| kind.key == policy.kind)
                    .map_or(policy.kind.as_str(), |kind| kind.kind.as_str()),
                word.as_str(),
            )),
            PolicyRule::Word { .. } => None,
        })
        .collect()
}

/// The keeper of the installed record of a dev start: a host in this process over memory, with the packages sheet.
///
/// # Errors
/// [`HostRefused`] when the host cannot be opened or the thread that drives it cannot be made.
pub fn dev_records() -> Result<HostRecords, HostRefused> {
    let (host, runtime) = dev_host()?;
    Ok(HostRecords::new(host, runtime, system_millis))
}

/// The host of a dev start (in this process, over memory, with the packages sheet) and the runtime that drives it; the keeper of the
/// installed record and the trust reads share both.
///
/// # Errors
/// [`HostRefused`] when the host cannot be opened or the thread that drives it cannot be made.
pub fn dev_host() -> Result<(Arc<ObjectHost>, Arc<tokio::runtime::Runtime>), HostRefused> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|e| HostRefused(format!("runtime: {e}")))?;
    let host = runtime.block_on(open_host(":memory:", SHEET))?;
    Ok((host, Arc::new(runtime)))
}
