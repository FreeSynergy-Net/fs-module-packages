//! Pattern: Adapter - `ureq` as the [`Fetch`] object of the scheme `https`.

use std::io::{Read, Write};
use std::time::Duration;

use fs_kernel_registry::Keyed;
use fs_package::{Fetch, FetchError, Watch};

/// `https` only, also after a redirect. The limit and the stop are held by the writer of the flow.
#[derive(Debug, Clone)]
pub struct Https(ureq::Agent);

impl Default for Https {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(5)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_recv_body(Some(Duration::from_secs(15 * 60)))
            .build();
        Self(config.into())
    }
}

impl Keyed for Https {
    fn key(&self) -> &'static str {
        "https"
    }
}

impl Fetch for Https {
    fn fetch(
        &self,
        url: &str,
        _limit: u64,
        into: &mut dyn Write,
        watch: &dyn Watch,
    ) -> Result<(), FetchError> {
        let failed = |e: &dyn std::fmt::Display| FetchError::Failed(e.to_string());
        let mut answer = self.0.get(url).call().map_err(|e| failed(&e))?;
        let mut body = answer.body_mut().as_reader();
        let mut piece = vec![0_u8; 64 * 1024];
        loop {
            if watch.cancelled() {
                return Err(FetchError::Cancelled);
            }
            let got = body.read(&mut piece).map_err(|e| failed(&e))?;
            if got == 0 {
                return Ok(());
            }
            into.write_all(&piece[..got]).map_err(|e| failed(&e))?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Go;

    impl Watch for Go {
        fn progress(&self, _: u64, _: u64) {}
        fn cancelled(&self) -> bool {
            false
        }
    }

    #[test]
    fn an_address_without_tls_is_never_asked() {
        let mut got = Vec::new();
        let answer = Https::default().fetch("http://127.0.0.1:9/x", 10, &mut got, &Go);
        assert!(matches!(answer, Err(FetchError::Failed(why)) if why.contains("https")));
        assert_eq!(got, [] as [u8; 0]);
    }
}
