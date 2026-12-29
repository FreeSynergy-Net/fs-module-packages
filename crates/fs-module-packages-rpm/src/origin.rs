//! Where an installed package came from, as `rpm` records it.
//!
//! Pattern: Adapter - what `rpm` says of the signatures of an installed package, read into the `Origin` of fs-core-os.
//!
//! The signature claims come from the header of the installed package (`rpm -q`, `%{OPENPGP:pgpsig}`, an array: one value per
//! signature; before rpm 6 `%{RSAHEADER:pgpsig}` and `%{DSAHEADER:pgpsig}`). The header id is an UNVERIFIED claim: a package installed
//! with the signature check off can carry any id. It only selects which packages may be OFFERED an update; the update's own signed
//! fetch and verify stays the security. The repository is NOT asked (one `dnf` start per package made a listing of 34 packages take
//! 9 s): `repo` is always `None`. Every question: no shell, the exact name after `--`, `LC_ALL=C` (the commander sets it), bounded
//! output. What does not parse exactly is `Origin::Unknown`, never a guess. Written with AI help (Claude Sonnet 5.5).

use fs_core_os::{Fingerprint, KeyId, Origin, OsRefusal as Refusal, SignatureClaim};
use fs_core_value::{CheckedName as _, PackageName};

use crate::rpm::Rpm;

/// More than this many bytes of an answer is not read (a signature line is about 100 bytes).
pub(crate) const BOUND: usize = 16 * 1024;
/// rpm 6 and later: one line per signature, an instance starts with `@name`.
const SIGNATURES: &str = "@%{NAME}\\n[%{OPENPGP:pgpsig}\\n]";
/// rpm 4: the two header signatures of an instance.
const SIGNATURES_OLD: &str = "@%{NAME}\\n%{RSAHEADER:pgpsig}\\n%{DSAHEADER:pgpsig}\\n";

/// The claim a single line of `pgpsig` makes: the last comma-separated part must be exactly `Key ID <16 hex>` or
/// `Key fingerprint <hex>`. Text of another language, or anything else, claims nothing.
fn line_claim(line: &str) -> Option<SignatureClaim> {
    let last = line.rsplit(", ").next()?;
    if let Some(id) = last.strip_prefix("Key ID ") {
        return KeyId::parse(&id.to_ascii_lowercase()).map(SignatureClaim::KeyId);
    }
    let full = last.strip_prefix("Key fingerprint ")?;
    Fingerprint::parse(&full.to_ascii_lowercase()).map(SignatureClaim::Fingerprint)
}

/// The claims all instances in `out` agree on (empty: none names one). `Err`: the answer cannot be trusted as a whole: more than
/// [`BOUND`] bytes, text before the first instance, an instance of another name, or instances that do not name the same signatures.
pub(crate) fn read(out: &str, name: &PackageName) -> Result<Vec<SignatureClaim>, ()> {
    if out.len() > BOUND {
        return Err(());
    }
    let mut instances: Vec<(&str, Vec<SignatureClaim>)> = Vec::new();
    for line in out.lines() {
        if let Some(named) = line.strip_prefix('@') {
            instances.push((named, Vec::new()));
        } else {
            let (_, found) = instances.last_mut().ok_or(())?;
            found.extend(line_claim(line));
        }
    }
    let mut same: Option<Vec<SignatureClaim>> = None;
    for (named, mut found) in instances {
        if named != name.as_str() {
            return Err(());
        }
        found.sort_by_key(|claim| format!("{claim:?}"));
        found.dedup();
        match &same {
            Some(before) if *before != found => return Err(()),
            _ => same = Some(found),
        }
    }
    Ok(same.unwrap_or_default())
}

impl Rpm {
    /// `rpm` for the claims; the two header signatures (rpm 4) when the rpm 6 query fails (the tag is unknown, exit code not 0) OR
    /// exits 0 and names no claim (a package signed by an older `rpmsign` has no such line, while `RSAHEADER` carries the id). An
    /// answer that cannot be trusted (instances that disagree, another name, over the bound) is final: no second try.
    fn signatures_of(&self, name: &PackageName) -> Result<Option<Vec<SignatureClaim>>, Refusal> {
        for format in [SIGNATURES, SIGNATURES_OLD] {
            let ended = self.ask(&["-q", "--qf", format, "--", name.as_str()])?;
            if ended.code != Some(0) {
                continue;
            }
            match read(&ended.out, name) {
                Err(()) => return Ok(None),
                Ok(found) if !found.is_empty() => return Ok(Some(found)),
                Ok(_) => {}
            }
        }
        Ok(None)
    }

    /// Where the installed package `name` came from. The signer decides; the repository hint is not asked, `repo` is `None`.
    pub(crate) fn origin_of(&self, name: &PackageName) -> Result<Origin, Refusal> {
        Ok(match self.signatures_of(name)? {
            Some(signatures) => Origin::Known {
                signatures,
                repo: None,
            },
            None => Origin::Unknown,
        })
    }
}
