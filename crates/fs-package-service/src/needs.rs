//! Pattern: Template Method - before the files of a set are handed to the system as administrator, every requirement
//! that is OURS must be met, by what the system has or by what a file of the set provides. The OS object answers the
//! questions as the person; what counts as ours is data ([`Ours`]). The package manager stays the judge of everything
//! else, and it cannot take one of ours from our channel: that repository is off for the run (`rpm.rs`).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use fs_os_rpm::{Capability, Provision, Relation, RequiredVersion, Requirement, Requirements};
use fs_package::{Ready, Reason, Stop};

use crate::desk::{Desk, reason};
use crate::system::OsObject;

/// Which capability names are ours: those that start with one of the prefixes of the table.
#[derive(Debug, Clone)]
pub(crate) struct Ours(Vec<String>);

impl Ours {
    pub(crate) fn new<'a>(prefixes: impl IntoIterator<Item = &'a str>) -> Self {
        Self(prefixes.into_iter().map(str::to_owned).collect())
    }

    fn counts(&self, name: &str) -> bool {
        self.0.iter().any(|p| name.starts_with(p.as_str()))
    }

    /// Whether a rich dependency (`(a if b)`) names something of ours anywhere.
    fn named_in(&self, expression: &str) -> bool {
        let apart = |c: char| c == '(' || c == ')' || c.is_whitespace();
        expression.split(apart).any(|word| self.counts(word))
    }
}

/// Pattern: Value Object - a version as far as it can be compared without a guess: dotted numbers (compared as `rpm`
/// does, `1.0` is older than `1.0.0`), and the release behind the `-`. Anything else is not comparable.
struct Numbered<'a> {
    version: Vec<u64>,
    release: Option<&'a str>,
}

fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

impl<'a> Numbered<'a> {
    fn parse(text: &'a RequiredVersion) -> Option<Self> {
        let text = text.as_str();
        let text = text.strip_prefix("0:").unwrap_or(text);
        let (version, release) = match text.split_once('-') {
            Some((version, release)) => (version, Some(release)),
            None => (text, None),
        };
        Some(Self {
            version: version.split('.').map(number).collect::<Option<_>>()?,
            release,
        })
    }

    /// Where this provided version stands to the required one; a required release counts only when both are numbers.
    fn placed(&self, required: &Self) -> Option<Ordering> {
        match (self.version.cmp(&required.version), required.release) {
            (Ordering::Equal, Some(wanted)) => Some(number(self.release?)?.cmp(&number(wanted)?)),
            (order, _) => Some(order),
        }
    }
}

/// The relations of `rpm`, a closed set read here and nowhere else.
fn holds(relation: Relation, placed: Ordering) -> bool {
    match relation {
        Relation::Less => placed.is_lt(),
        Relation::LessOrEqual => placed.is_le(),
        Relation::Equal => placed.is_eq(),
        Relation::GreaterOrEqual => placed.is_ge(),
        Relation::Greater => placed.is_gt(),
    }
}

/// How one requirement stands. A later variant of the same name never replaces a worse one.
enum Met {
    Yes,
    Missing,
    Older,
    Unclear,
}

/// Whether one of `provides` answers `name` within `bound`: `Yes`, `Older` (all of them are too old), `Unclear` (none
/// can be compared) or `Missing` (none has the name, or none fits for another reason).
fn among(
    provides: &[Requirement],
    name: &Capability,
    bound: Option<&(Relation, RequiredVersion)>,
) -> Met {
    let mut answer = Met::Missing;
    for one in provides {
        let Requirement::Plain(offered, version) = one else {
            continue;
        };
        if offered != name {
            continue;
        }
        let Some((relation, wanted)) = bound else {
            return Met::Yes;
        };
        let placed = version
            .as_ref()
            .and_then(|(_, has)| Numbered::parse(has)?.placed(&Numbered::parse(wanted)?));
        match placed {
            Some(placed) if holds(*relation, placed) => return Met::Yes,
            Some(Ordering::Less) => answer = Met::Older,
            Some(_) => {}
            None => answer = Met::Unclear,
        }
    }
    answer
}

/// What the system has of `name`, asked only when no file of the set answers it.
fn installed(
    system: &dyn Requirements,
    name: &Capability,
    bound: Option<&(Relation, RequiredVersion)>,
) -> Result<Met, fs_kernel_interfaces::module::Refusal> {
    if matches!(system.provided(name)?, Provision::Missing) {
        return Ok(Met::Missing);
    }
    if bound.is_none() {
        return Ok(Met::Yes);
    }
    Ok(match among(&system.versions(name)?, name, bound) {
        // it is there, so "no line about it" only means: its version cannot be seen
        Met::Missing => Met::Unclear,
        other => other,
    })
}

impl Desk {
    /// Refuses before the person is asked for root: `needs <name> ...` for every capability of ours that neither the
    /// system nor a file of the set provides, `needs-newer <name> ...` for one the system has too old, `needs-rich` for
    /// a rich dependency that names one of ours. A system that cannot be asked, or a version that cannot be compared,
    /// refuses too (`requires-unknown`): never "probably there". Blocking, no root rights; the bytes are the checked
    /// ones of the [`Ready`]s, and all of them are checked before the first is read.
    pub(crate) fn needs_met(&self, on: &dyn OsObject, set: &[Ready]) -> Result<(), Stop> {
        let Some(system) = on.requirements() else {
            return Ok(());
        };
        let unknown = |why: &fs_kernel_interfaces::module::Refusal| reason("requires-unknown", why);
        let mut provides = Vec::new();
        let mut asked = Vec::new();
        for ready in set {
            provides.extend(
                system
                    .provides(ready.staged())
                    .map_err(|why| unknown(&why))?,
            );
            asked.extend(system.of(ready.staged()).map_err(|why| unknown(&why))?);
        }
        let mut missing = BTreeSet::new();
        let mut older = BTreeSet::new();
        for one in &asked {
            let (name, bound) = match one {
                Requirement::Plain(name, bound) if self.ours.counts(name.as_str()) => {
                    (name, bound.as_ref())
                }
                Requirement::Rich(rich) if self.ours.named_in(rich.as_str()) => {
                    return Err(Reason::new("needs-rich").with(rich.as_str()));
                }
                _ => continue,
            };
            let mut met = among(&provides, name, bound);
            if !matches!(met, Met::Yes) {
                met = installed(system, name, bound).map_err(|why| unknown(&why))?;
            }
            match met {
                Met::Yes => {}
                Met::Missing => {
                    missing.insert(name.as_str());
                }
                Met::Older => {
                    older.insert(name.as_str());
                }
                Met::Unclear => {
                    return Err(Reason::new("requires-unknown").with(name.as_str()));
                }
            }
        }
        let named =
            |code, names: BTreeSet<&str>| names.into_iter().fold(Reason::new(code), Reason::with);
        match (missing.is_empty(), older.is_empty()) {
            (false, _) => Err(named("needs", missing)),
            (true, false) => Err(named("needs-newer", older)),
            (true, true) => Ok(()),
        }
    }
}
