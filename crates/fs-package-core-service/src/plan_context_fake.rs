//! FAKE (feature `dev-fakes` only): a plan context with fixed values (the same user, boot, time and nonce every time). Not reachable from
//! the shipped binary, like the other fakes.
//!
//! Pattern: Null Object - fixed answers, so the plan bytes of a test are known.

use std::time::Duration;

use fs_core_os::{PlanNonce, UserId};
use fs_core_time::{BootId, Ticks};

use crate::plan_writer::PlanContext;

/// The nonce of the fake, as 32 hex digits.
pub const FIXED_NONCE: &str = "00112233445566778899aabbccddeeff";
/// The boot id of the fake, as 32 hex digits.
pub const FIXED_BOOT: &str = "0123456789abcdef0123456789abcdef";

/// The fixed context: user 1000, [`FIXED_BOOT`], expires 600 seconds after boot, [`FIXED_NONCE`].
#[derive(Clone, Copy, Debug, Default)]
pub struct FixedContext;

impl PlanContext for FixedContext {
    fn user(&self) -> UserId {
        UserId::from_unix_uid(1000)
    }

    fn boot(&self) -> BootId {
        BootId::parse(FIXED_BOOT).expect("a fixed boot id")
    }

    fn expires(&self) -> Ticks {
        Ticks::since_boot(Duration::from_secs(600))
    }

    fn nonce(&self) -> PlanNonce {
        PlanNonce::from_hex(FIXED_NONCE).expect("a fixed nonce")
    }
}
