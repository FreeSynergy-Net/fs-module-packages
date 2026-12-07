//! Pattern: Registry + fold – asks every gate and only then hands out an [`Admitted`].

use std::sync::Arc;

use fs_kernel_catalogs::registry::{Refused, Registry};
use fs_kernel_catalogs::software::Offer;
use fs_kernel_signing::Verifier;

use crate::rules::{ComingSoon, NeedsStore, NoFileForThisMachine, NotSupported, Unsigned};
use crate::{
    Admitted, Candidate, Gate, Kinds, Machine, Reason, Refusal, Refusals, Ruling, Subject,
};

/// The name under which the fold itself refuses.
pub const FOLD: &str = "gates";

/// The gates of one module. It starts with the five standard gates and can only get more: there is no way to build
/// one without them, to take one out or to put another object under a key that is taken.
#[derive(Debug)]
pub struct Gates {
    registry: Registry<dyn Gate>,
}

impl Gates {
    /// The five gates `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported` and `unsigned`.
    /// `kinds` are the kinds of package, `verifiers` the signature checks that exist (the same registry the download
    /// is checked with).
    ///
    /// # Errors
    /// [`Refused`] when two gates have one key (a mistake in this crate).
    pub fn standard(kinds: Kinds, verifiers: Arc<Registry<dyn Verifier>>) -> Result<Self, Refused> {
        let kinds = Arc::new(kinds);
        let mut registry: Registry<dyn Gate> = Registry::new();
        registry
            .register(Box::new(ComingSoon::new(kinds.clone())))?
            .register(Box::new(NotSupported::new(kinds)))?
            .register(Box::new(NeedsStore))?
            .register(Box::new(Unsigned::new(verifiers)))?
            .register(Box::new(NoFileForThisMachine))?;
        Ok(Self { registry })
    }

    /// One more gate. It can only take away: every gate must pass.
    ///
    /// # Errors
    /// [`Refused`] when the key is empty or taken; nothing changed.
    pub fn add(&mut self, gate: Box<dyn Gate>) -> Result<(), Refused> {
        self.registry.register(gate).map(|_| ())
    }

    /// May this offer be installed on this machine, and with which file?
    ///
    /// The candidates are chosen here, never by the caller: only files of the newest release that has a file for a
    /// target of the machine, in the order of the targets. A refused file may give way to another file of the SAME
    /// release, never to an older release. Every gate is asked about every candidate that is tried. "Newest" is the
    /// order of `offer.releases`, which the reader of the catalog guarantees.
    ///
    /// # Errors
    /// [`Refusals`]: every "no" about the first candidate (or about the offer, when it has no file here).
    pub fn judge<'o>(&self, offer: &'o Offer, machine: &Machine) -> Result<Admitted<'o>, Refusals> {
        let release = offer.releases.iter().find(|r| {
            machine
                .targets
                .iter()
                .any(|target| r.artifact(target).is_some())
        });
        let mut first = None;
        if let Some(release) = release {
            for artifact in machine.targets.iter().filter_map(|t| release.artifact(t)) {
                let candidate = Candidate::new(release, artifact);
                let refused = self.ask(&Subject::new(offer, machine, Some(candidate)));
                match Refusals::of(refused) {
                    None => return Ok(Admitted::new(offer, release, artifact)),
                    Some(refusals) => {
                        first.get_or_insert(refusals);
                    }
                }
            }
        }
        Err(first.unwrap_or_else(|| {
            // Whatever the gates say: no file, no token.
            let none = Refusal::undecided(FOLD, Reason::new("no-candidate"));
            Refusals::at_least(self.ask(&Subject::new(offer, machine, None)), none)
        }))
    }

    /// Every "no" about one subject, in the key order of the gates; a refusal of the fold itself comes last.
    fn ask(&self, subject: &Subject<'_>) -> Vec<Refusal> {
        let mut all: Vec<Refusal> = self
            .registry
            .iter()
            .filter_map(|gate| match gate.ask(subject) {
                Ruling::Pass => None,
                Ruling::Refuse(reason) => Some(Refusal::refused(gate.key(), reason)),
                Ruling::CannotDecide(reason) => Some(Refusal::undecided(gate.key(), reason)),
            })
            .collect();
        // A file that names another package or version than the entry it stands in is not trusted to be either.
        if let Some(candidate) = subject.candidate {
            let cell = &candidate.artifact.cell;
            if cell.package != subject.offer.name || cell.version != candidate.release.version {
                all.push(Refusal::undecided(FOLD, Reason::new("file-mismatch")));
            }
        }
        all
    }
}
