//! Pattern: Registry + fold – asks every gate and only then hands out an [`Admitted`].

use fs_kernel_catalogs::registry::Registry;
use fs_kernel_catalogs::software::Offer;

use crate::{Admitted, Candidate, Gate, Machine, Reason, Refusal, Refusals, Ruling, Subject};

/// The gates that must be there. A registry without one of them admits nothing. A further MANDATORY gate means
/// changing this constant; an additional gate that is merely registered changes no existing file.
pub const REQUIRED: [&str; 5] = [
    "coming-soon",
    "needs-store",
    "no-file-for-this-machine",
    "not-supported",
    "unsigned",
];

/// The name under which the fold itself refuses.
pub const FOLD: &str = "gates";

/// The gates of one module.
#[derive(Debug)]
pub struct Gates {
    registry: Registry<dyn Gate>,
}

impl Gates {
    /// The gates in this registry (see [`rules::standard`](crate::rules::standard)).
    #[must_use]
    pub fn new(registry: Registry<dyn Gate>) -> Self {
        Self { registry }
    }

    /// May this offer be installed on this machine, and with which file?
    ///
    /// The candidates are chosen here, never by the caller: only files of the newest release that has a file for a
    /// target of the machine, in the order of the targets. A refused file may give way to another file of the SAME
    /// release, never to an older release. Every gate is asked about every candidate that is tried.
    ///
    /// # Errors
    /// [`Refusals`]: every "no" about the first candidate (or about the offer, when it has no file here).
    pub fn judge(&self, offer: &Offer, machine: &Machine) -> Result<Admitted, Refusals> {
        let release = offer.releases.iter().find(|r| {
            machine
                .targets
                .iter()
                .any(|target| r.artifact(target).is_some())
        });
        let candidates = release.into_iter().flat_map(|r| {
            machine
                .targets
                .iter()
                .filter_map(move |t| r.artifact(t).map(|a| Candidate::new(r, a)))
        });
        let mut first = None;
        for candidate in candidates {
            match self.one(&Subject::new(offer, machine, Some(candidate))) {
                Ok(admitted) => return Ok(admitted),
                Err(refusals) => {
                    first.get_or_insert(refusals);
                }
            }
        }
        match first {
            Some(refusals) => Err(refusals),
            None => self.one(&Subject::new(offer, machine, None)),
        }
    }

    fn one(&self, subject: &Subject<'_>) -> Result<Admitted, Refusals> {
        let missing = REQUIRED
            .iter()
            .filter(|key| self.registry.get(key).is_none())
            .map(|key| Refusal::undecided(key, Reason::new("gate-missing")));
        let asked = self
            .registry
            .iter()
            .filter_map(|gate| match gate.ask(subject) {
                Ruling::Pass => None,
                Ruling::Refuse(reason) => Some(Refusal::refused(gate.key(), reason)),
                Ruling::CannotDecide(reason) => Some(Refusal::undecided(gate.key(), reason)),
            });
        let mut all: Vec<Refusal> = missing.chain(asked).collect();
        all.sort_by(|a, b| a.gate.cmp(&b.gate));

        // Whatever the gates say: no file, no token.
        let Some(candidate) = subject.candidate else {
            let none = Refusal::undecided(FOLD, Reason::new("no-candidate"));
            return Err(Refusals::at_least(all, none));
        };
        // A file that names another package or version than the entry it stands in is not trusted to be either.
        let cell = &candidate.artifact.cell;
        if cell.package != subject.offer.name || cell.version != candidate.release.version {
            all.push(Refusal::undecided(FOLD, Reason::new("file-mismatch")));
        }
        match Refusals::of(all) {
            Some(refusals) => Err(refusals),
            None => Ok(Admitted::new(
                subject.offer.name.clone(),
                candidate.release.version.clone(),
                candidate.artifact.clone(),
            )),
        }
    }
}
