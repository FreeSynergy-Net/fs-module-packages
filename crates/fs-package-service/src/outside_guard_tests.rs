//! Pattern: Unit test with doubles - the guard of the outside list: the work is bounded to a constant number of
//! questions per offered row, and more than the most asked names are refused, never cut.

use std::sync::atomic::Ordering;

use fs_kernel_catalogs::SourceId;
use fs_kernel_catalogs::software::PackageName;

use super::{System, system, who};
use crate::listing::{Listed, NamesReply, OfferNames};
use crate::outside::of;

/// An offer of this many generated names.
struct Many(usize);

impl OfferNames for Many {
    fn names(&self) -> NamesReply<'_> {
        let all = (0..self.0)
            .map(|number| Listed {
                package: PackageName::new(&format!("fs-pkg-{number}")).unwrap(),
                source: SourceId("reference".to_owned()),
            })
            .collect();
        Box::pin(std::future::ready(Ok(all)))
    }
}

/// A system that has every one of the `count` generated names.
fn full(count: usize) -> std::sync::Arc<System> {
    let mut made = std::sync::Arc::into_inner(system(&[])).expect("one owner");
    for number in 0..count {
        let name: &'static str = Box::leak(format!("fs-pkg-{number}").into_boxed_str());
        made.has.insert(name, "1.0.0");
    }
    std::sync::Arc::new(made)
}

/// This bounds the work to a constant per row: at most two questions (presence, origin), never a per-row install,
/// update or files question. Each question is one `rpm -q` (about 10 ms), so 200 rows stay far below the 10 s a read
/// gets from the host. A batch question for all rows is the card K1b (it needs a contract operation).
#[tokio::test]
async fn the_listing_asks_at_most_two_questions_per_offered_row() {
    const ROWS: usize = 200;
    let system = full(ROWS);
    let rows = of(system.clone(), &Many(ROWS), &who(), &[]).await;
    assert_eq!(rows.len(), ROWS, "all present");
    let state = system.asked.load(Ordering::Relaxed);
    let origin = system.origin_asked.load(Ordering::Relaxed);
    assert!(
        state <= ROWS,
        "at most one presence question per row: {state}"
    );
    assert!(
        origin <= ROWS,
        "at most one origin question per row: {origin}"
    );
    assert!(state + origin <= 2 * ROWS, "total {}", state + origin);
    assert_eq!(
        system.other_commands.load(Ordering::Relaxed),
        0,
        "no question of another kind per row"
    );
}

#[tokio::test]
async fn more_than_the_most_asked_names_are_refused_and_never_cut() {
    let system = full(201);
    let rows = of(system.clone(), &Many(201), &who(), &[]).await;
    assert!(rows.is_empty(), "nothing is listed");
    assert_eq!(system.asked.load(Ordering::Relaxed), 0, "nothing is asked");
    assert_eq!(system.origin_asked.load(Ordering::Relaxed), 0);
}

/// Really parallel (more than one question at once) and bounded (never more than eight at once).
#[tokio::test]
async fn the_questions_run_at_the_same_time_but_never_more_than_eight() {
    let mut made = std::sync::Arc::into_inner(full(40)).expect("one owner");
    made.delay = std::time::Duration::from_millis(20);
    let made = std::sync::Arc::new(made);
    let _ = of(made.clone(), &Many(40), &who(), &[]).await;
    let most = made.most.load(Ordering::SeqCst);
    assert!(most > 1, "asked one after the other: {most}");
    assert!(most <= 8, "more than eight at once: {most}");
}

/// Every question takes 20 ms (one external process in life). Asked one after the other, 40 rows would need 40 x 2 x 20 ms
/// = 1.6 s; asked in parallel the listing is clearly faster, and rows and order are the same as without any delay.
#[tokio::test]
async fn slow_questions_are_asked_in_parallel_and_the_order_stays() {
    const ROWS: usize = 40;
    let quick = of(full(ROWS), &Many(ROWS), &who(), &[]).await;
    let mut made = std::sync::Arc::into_inner(full(ROWS)).expect("one owner");
    made.delay = std::time::Duration::from_millis(20);
    let started = std::time::Instant::now();
    let slow = of(std::sync::Arc::new(made), &Many(ROWS), &who(), &[]).await;
    let took = started.elapsed();
    eprintln!("40 rows, 20 ms per question: {took:?}");
    assert!(
        took < std::time::Duration::from_millis(900),
        "sequential would need 1.6 s: {took:?}"
    );
    assert_eq!(slow.len(), ROWS);
    let shown = |rows: &[fs_kernel_interfaces::module::RecordView]| {
        rows.iter()
            .map(|row| format!("{row:?}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&slow), shown(&quick), "same rows, same order");
}
