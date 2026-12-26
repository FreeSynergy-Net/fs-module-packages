//! The pages of one sync.
//!
//! Pattern: Builder (a stable split of the full table into pages). The entries are put in a stable order (kind, then package), one
//! line per package (`kind TAB package TAB generation TAB program,program`); a page takes lines while it holds fewer than the page's
//! packages and its text stays within the page's bytes. The same table gives the same pages.
use fs_core_value::{CheckedName, ProgramName};

use crate::{Bounds, SyncEntry, SyncPage, SyncTable};

/// The line of one entry on a page.
#[must_use]
pub fn page_line(entry: &SyncEntry) -> String {
    let owner = entry.programs.owner();
    let names: Vec<&str> = entry
        .programs
        .programs()
        .iter()
        .map(ProgramName::as_str)
        .collect();
    format!(
        "{}\t{}\t{}\t{}",
        owner.kind,
        owner.package.as_str(),
        entry.generation.value(),
        names.join(",")
    )
}

/// The text of a page: its lines, one per package, separated by a line feed.
#[must_use]
pub fn page_text(page: &SyncPage) -> String {
    let lines: Vec<String> = page.packages.iter().map(page_line).collect();
    lines.join("\n")
}

/// The table needs more pages than the bound allows (or one line alone is over the bytes of a page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPages;

/// The pages of `table`, in order.
///
/// # Errors
/// [`TooManyPages`]: nothing is sent.
pub fn pages(table: &SyncTable, bounds: &Bounds) -> Result<Vec<SyncPage>, TooManyPages> {
    let data = bounds.data();
    let mut entries = table.packages.clone();
    entries.sort_by(|left, right| {
        let (left, right) = (left.programs.owner(), right.programs.owner());
        (left.kind.text(), left.package.as_str()).cmp(&(right.kind.text(), right.package.as_str()))
    });
    let mut split: Vec<Vec<SyncEntry>> = Vec::new();
    let mut bytes = 0;
    for entry in entries {
        let length = page_line(&entry).len();
        if length > data.page_bytes {
            return Err(TooManyPages);
        }
        match split.last_mut() {
            Some(page)
                if page.len() < data.page_packages && bytes + 1 + length <= data.page_bytes =>
            {
                bytes += 1 + length;
                page.push(entry);
            }
            _ => {
                bytes = length;
                split.push(vec![entry]);
            }
        }
    }
    if split.is_empty() {
        split.push(Vec::new());
    }
    let count = u32::try_from(split.len()).map_err(|_| TooManyPages)?;
    if count > data.pages {
        return Err(TooManyPages);
    }
    Ok(split
        .into_iter()
        .zip(1..)
        .map(|(packages, page)| SyncPage {
            table_generation: table.table_generation,
            page,
            pages: count,
            packages,
        })
        .collect())
}
