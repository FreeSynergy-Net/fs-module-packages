//! Pattern: Value Object - the window of a list a page query asks for, and the page of it.

use std::ops::Range;

use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal};

/// The most records of one page.
const PAGE: usize = 200;

/// The places of a list of `length` a query asks for; the cursor is the number of records before them.
pub(crate) fn span(length: usize, query: &PageQuery) -> Result<(Range<usize>, String), Refusal> {
    let from: usize = if query.cursor.is_empty() {
        0
    } else {
        query
            .cursor
            .parse()
            .map_err(|_| Refusal::from_wire("bad-arguments", 400, "not a cursor", None))?
    };
    let most = match usize::try_from(query.limit) {
        Ok(0) | Err(_) => PAGE,
        Ok(n) => n.min(PAGE),
    };
    let from = from.min(length);
    let to = from.saturating_add(most).min(length);
    let next = if to < length {
        to.to_string()
    } else {
        String::new()
    };
    Ok((from..to, next))
}

/// The part of `all` a query asks for.
pub(crate) fn window<'a, T>(all: &'a [T], query: &PageQuery) -> Result<(&'a [T], String), Refusal> {
    let (places, next) = span(all.len(), query)?;
    Ok((&all[places], next))
}

pub(crate) fn page(records: Vec<RecordView>, next: String, total: usize) -> Page {
    let mut page = Page::default();
    page.records = records;
    page.next = next;
    page.total = u64::try_from(total).ok();
    page
}
