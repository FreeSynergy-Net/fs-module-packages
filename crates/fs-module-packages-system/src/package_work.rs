//! Whether a package manager is at work.
//!
//! Pattern: Result Object (a closed set of three, matched in this one file) - the answer of [`PackageSystem::at_work`](crate::PackageSystem::at_work). Fail closed: only
//! `Idle` lets a host act (end a module, restart its own file); `Busy` and `Unknown` both wait, so a lock that cannot be read never reads as free.
//! Callers decide ONLY by [`PackageWork::settled`], never by their own `match` over the variants (the enum is `non_exhaustive`: a new kind of answer must wait
//! until the one place that says what settles has decided about it). `Idle` is a snapshot: a transaction can start right after it, so a host reads it again before it acts.

/// Pattern: Result Object - is a package manager of this system at work (its lock held, its transaction open)?
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PackageWork {
    /// Nothing is at work: the lock is there to be taken (or the system has none) and was read.
    Idle,
    /// A package manager is at work (its lock is held).
    Busy,
    /// It could not be read (no right, no file, a program that failed). Counts as at work.
    Unknown,
}

impl PackageWork {
    /// Whether it is fair to act now: ONLY when nothing is at work and that was read.
    #[must_use]
    pub fn settled(self) -> bool {
        match self {
            Self::Idle => true,
            Self::Busy | Self::Unknown => false,
        }
    }
}
