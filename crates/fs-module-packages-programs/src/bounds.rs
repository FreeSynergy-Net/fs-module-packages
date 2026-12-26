//! The bounds of the programs push, as module data.
//!
//! Pattern: Value Object (checked when it is built from the data: a time box that cannot hold the retries is refused, so the bound
//! cannot quietly cut the retry count; a page bound of zero is refused; a sync must hold at least [`LEAST_CAPACITY`] packages:
//! packages per page times pages). The defaults are the agreed module data; a host reads its
//! own values into a [`BoundsData`] and checks them with [`Bounds::new`].

use std::time::Duration;

/// The fewest packages one sync must be able to hold (packages per page times pages). The default bounds hold 15 x 128 = 1920.
pub const LEAST_CAPACITY: usize = 1000;

/// Why a set of bounds is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BoundsRefusal {
    /// The time box of a job is smaller than the retries times the call bound.
    TimeBoxTooSmall,
    /// A page bound (packages, bytes or pages of a sync) is zero.
    PageBoundZero,
    /// Packages per page times pages is below [`LEAST_CAPACITY`].
    CapacityTooSmall,
}

/// The bounds as the module data holds them, not yet checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundsData {
    /// The retries of one unanswered call (the first call is not counted).
    pub retries: u32,
    /// The time box all retries of a job must fit in, counted from its start.
    pub job_time_box: Duration,
    /// The bound of one call (a call with no answer in it is `Unreachable`).
    pub call: Duration,
    /// The age after which a journal entry is shown as a notice.
    pub stale_journal: Duration,
    /// The age after which the workflow host drops a staged list or staged sync pages (its rule; shared data).
    pub stage: Duration,
    /// The least time between two syncs that answer hellos.
    pub hello_spacing: Duration,
    /// The most packages on one page of a sync.
    pub page_packages: usize,
    /// The most bytes of text on one page of a sync.
    pub page_bytes: usize,
    /// The most pages of one sync.
    pub pages: u32,
}

impl Default for BoundsData {
    /// 3 retries, 30 seconds time box of a job, 5 seconds per call, 7 days stale journal, 1 hour stage, 5 seconds between two
    /// syncs that answer hellos, 15 packages and 1 KiB per page, 128 pages (a capacity of 1920 packages).
    fn default() -> Self {
        Self {
            retries: 3,
            job_time_box: Duration::from_secs(30),
            call: Duration::from_secs(5),
            stale_journal: Duration::from_hours(7 * 24),
            stage: Duration::from_hours(1),
            hello_spacing: Duration::from_secs(5),
            page_packages: 15,
            page_bytes: 1024,
            pages: 128,
        }
    }
}

/// The checked bounds of the push (the default is the default data, which passes the check).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds(BoundsData);

impl Bounds {
    /// The bounds of `data`.
    ///
    /// # Errors
    /// [`BoundsRefusal::TimeBoxTooSmall`] when the time box is smaller than the retries times the call bound;
    /// [`BoundsRefusal::PageBoundZero`] when a page bound is zero; [`BoundsRefusal::CapacityTooSmall`] when packages per page times
    /// pages is below [`LEAST_CAPACITY`].
    pub fn new(data: BoundsData) -> Result<Self, BoundsRefusal> {
        if data
            .call
            .checked_mul(data.retries)
            .is_none_or(|needed| data.job_time_box < needed)
        {
            return Err(BoundsRefusal::TimeBoxTooSmall);
        }
        if data.page_packages == 0 || data.page_bytes == 0 || data.pages == 0 {
            return Err(BoundsRefusal::PageBoundZero);
        }
        if capacity_of(&data) < LEAST_CAPACITY {
            return Err(BoundsRefusal::CapacityTooSmall);
        }
        Ok(Self(data))
    }

    /// The checked data.
    #[must_use]
    pub const fn data(&self) -> &BoundsData {
        &self.0
    }

    /// The retries of one unanswered call.
    #[must_use]
    pub const fn retries(&self) -> u32 {
        self.0.retries
    }

    /// The time box of one job.
    #[must_use]
    pub const fn job_time_box(&self) -> Duration {
        self.0.job_time_box
    }

    /// The bound of one call.
    #[must_use]
    pub const fn call(&self) -> Duration {
        self.0.call
    }

    /// The age of a journal entry after which it is shown to the person as a notice.
    #[must_use]
    pub const fn stale_journal(&self) -> Duration {
        self.0.stale_journal
    }

    /// The least time between two syncs that answer hellos.
    #[must_use]
    pub const fn hello_spacing(&self) -> Duration {
        self.0.hello_spacing
    }

    /// The most packages one sync can hold: packages per page times pages (long lines fill a page sooner).
    #[must_use]
    pub fn capacity(&self) -> usize {
        capacity_of(&self.0)
    }
}

fn capacity_of(data: &BoundsData) -> usize {
    data.page_packages
        .saturating_mul(usize::try_from(data.pages).unwrap_or(usize::MAX))
}
