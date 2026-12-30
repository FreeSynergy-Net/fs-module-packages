//! Pattern: Test Double (named so, shipped in the service only with the feature `dev-fakes`) – a fixed list of trust records.
//!
//! FAKE: the records are not read from anywhere; the caller hands them over (typed keys the rows make at test time). They are judged
//! by the same [`judge`] as the records of the object host, so a fixed record that does not hold trusts nobody here either. The fixed
//! set stands for the trust of either scope (a row of an install by plan uses it as the machine's trust).

use fs_door_client::Verified;
use fs_package::ReleaseKeys;

use crate::trusted_keys::{TrustRefusal, TrustScope, TrustedKey, TrustedKeys, judge};

/// The fixed trust records of a row.
#[derive(Clone, Debug, Default)]
pub struct FixedTrustedKeys(pub Vec<TrustedKey>);

impl TrustedKeys for FixedTrustedKeys {
    fn trusted(
        &self,
        _call: &Verified,
        _scope: TrustScope,
        at: u64,
    ) -> Result<ReleaseKeys, TrustRefusal> {
        judge(self.0.clone(), at)
    }
}
