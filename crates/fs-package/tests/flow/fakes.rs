//! Pattern: Test double – what the flow talks to: fetch, the signature check and the person watching.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_core_operators::{Operator, Outcome};
use fs_core_registry::Keyed;
use fs_operator_signature_openpgp::{Fingerprint, NAME, SignatureClaim};
use fs_package::{Fetch, FetchError, Watch};

/// What lies behind the addresses; remembers what was asked and where it was written.
#[derive(Default)]
pub struct World {
    pub pages: Mutex<BTreeMap<String, Vec<u8>>>,
    pub asked: Mutex<Vec<String>>,
}

pub struct Fake(pub &'static str, pub Arc<World>);

impl Keyed for Fake {
    fn key(&self) -> &'static str {
        self.0
    }
}

impl Fetch for Fake {
    fn fetch(
        &self,
        url: &str,
        _: u64,
        into: &mut dyn Write,
        _: &dyn Watch,
    ) -> Result<(), FetchError> {
        self.1.asked.lock().unwrap().push(url.to_owned());
        let page = self.1.pages.lock().unwrap().get(url).cloned();
        let page = page.ok_or_else(|| FetchError::Failed("not there".to_owned()))?;
        for piece in page.chunks(4) {
            // An object that does not care about a refused write: the module must still see it.
            let _ = into.write_all(piece);
        }
        Ok(())
    }
}

/// The signature check of the rows: says yes to the signature `good` by the key `says`, otherwise a coded no. Faulty on request:
/// it answers no with `refuse`, or answers in the name of another kind (`answer_as`). It keeps the last claim it was asked.
#[derive(Default)]
pub struct Check {
    /// The fingerprint of the yes (upper-case hex); the setup fills in the trusted key's when it is `None`.
    pub says: Option<String>,
    pub answer_as: Option<&'static str>,
    /// The code of the no it gives instead of a yes.
    pub refuse: Option<&'static str>,
    pub seen: Arc<Mutex<Option<SignatureClaim>>>,
}

impl Operator for Check {
    type Input = SignatureClaim;
    type Yes = Fingerprint;

    fn name(&self) -> &str {
        NAME
    }

    fn version(&self) -> u32 {
        1
    }

    fn decide(&self, claim: &SignatureClaim) -> Outcome<Fingerprint> {
        *self.seen.lock().unwrap() = Some(claim.clone());
        let by = self.answer_as.unwrap_or(NAME);
        if let Some(code) = self.refuse {
            return Outcome::no(by, code);
        }
        match claim.signature.as_deref() {
            None => Outcome::no(by, "signature-missing"),
            Some(b"good") if by == NAME => Outcome::Yes(Fingerprint(
                self.says.clone().expect("the setup names the signer"),
            )),
            Some(b"good") => Outcome::no(by, "key-unknown"),
            Some(_) => Outcome::no(by, "signature-invalid"),
        }
    }
}

#[derive(Default)]
pub struct Person {
    pub stop: AtomicBool,
    pub stop_at_progress: bool,
    pub done: AtomicUsize,
}

impl Watch for Person {
    fn progress(&self, done: u64, _: u64) {
        self.done
            .store(usize::try_from(done).unwrap(), Ordering::SeqCst);
        if self.stop_at_progress {
            self.stop.store(true, Ordering::SeqCst);
        }
    }
    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}
