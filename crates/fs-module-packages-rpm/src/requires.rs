//! The question "what does this file need, and does the system have it".
//!
//! Pattern: Strategy - [`Requirements`] and its object for `rpm` ([`Rpm`]). The question runs as the person, never as root. A file is
//! asked only through its `Staged` bytes: those exist only after the signature and the hash were checked (a hostile file never reaches
//! the parser of `rpm` before that). The answer is a courtesy so no root dialog is wasted; `dnf` stays the authority.
//! Written with AI help (Claude Sonnet 5.5).

use fs_kernel_signing::Staged;
use fs_lib_system_program::PrivateFile;
use fs_module_packages_system::OsRefusal as Refusal;

use crate::capability::{Capability, Provision, Requirement};
use crate::rpm::{Rpm, failed};

/// Pattern: Strategy - what a package file needs of the system, and what the system has.
pub trait Requirements: Send + Sync {
    /// What the checked file requires. Blocking, no root rights.
    ///
    /// # Errors
    /// `Failed` when the system cannot read the file or says something this object cannot read.
    fn of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal>;

    /// Whether the system has something that provides `capability`. Blocking, no root rights.
    ///
    /// # Errors
    /// `Failed` when the system cannot say; never read that as "missing".
    fn provided(&self, capability: &Capability) -> Result<Provision, Refusal>;

    /// What the checked file provides (`name`, or `name = version`). Blocking, no root rights. An object that cannot read it answers
    /// nothing, so no file of a set satisfies anything through it.
    ///
    /// # Errors
    /// `Failed` when the system cannot read the file or says something this object cannot read.
    fn provides(&self, _staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        Ok(Vec::new())
    }

    /// Every provide of the installed packages that provide `capability`, with its version. Asked only after
    /// [`Requirements::provided`] answered `Provided`. An object that cannot tell answers nothing: then no version is known.
    ///
    /// # Errors
    /// `Failed` when the system cannot say.
    fn versions(&self, _capability: &Capability) -> Result<Vec<Requirement>, Refusal> {
        Ok(Vec::new())
    }
}

/// Every line as one dependency; one that cannot be read fails them all.
fn parsed(out: &str, unreadable: &str) -> Result<Vec<Requirement>, Refusal> {
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| Requirement::parse(l).ok_or_else(|| failed(unreadable)))
        .collect()
}

impl Rpm {
    /// `rpm -qp <question>` of the staged bytes. A `Staged` holds only the bytes of its proof (`Staged::new` measures them), so no
    /// other bytes can reach this question.
    fn lines_of(
        &self,
        staged: &Staged,
        question: &str,
        unreadable: &str,
    ) -> Result<Vec<Requirement>, Refusal> {
        let file = PrivateFile::write(self.dir(), "rpm", staged.bytes())
            .map_err(|e| failed(&e.to_string()))?;
        let path = file
            .path()
            .to_str()
            .ok_or_else(|| failed("path-not-utf8"))?;
        let ended = self.ask(&["-qp", "--nomanifest", question, path])?;
        if ended.code != Some(0) {
            return Err(failed(&format!("rpm: {}", ended.error_text())));
        }
        parsed(&ended.out, unreadable)
    }
}

impl Requirements for Rpm {
    fn of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        self.lines_of(staged, "--requires", "unreadable-requires")
    }

    /// `rpm -q --whatprovides`: missing only when `rpm` says so in its own words and reports no error beside it.
    fn provided(&self, capability: &Capability) -> Result<Provision, Refusal> {
        let ended = self.ask(&["-q", "--whatprovides", "--", capability.as_str()])?;
        let said = format!("no package provides {}", capability.as_str());
        match ended.code {
            Some(0) if !ended.out.trim().is_empty() => Ok(Provision::Provided),
            Some(1) if ended.out.trim_end() == said && !ended.error_text().contains("error:") => {
                Ok(Provision::Missing)
            }
            _ => Err(failed(&format!("rpm: {}", ended.error_text()))),
        }
    }

    fn provides(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        self.lines_of(staged, "--provides", "unreadable-provides")
    }

    /// The provides of the installed packages that provide `capability`, one line each, as `rpm` writes a dependency.
    fn versions(&self, capability: &Capability) -> Result<Vec<Requirement>, Refusal> {
        const LINE: &str = "[%{PROVIDENAME} %{PROVIDEFLAGS:depflags} %{PROVIDEVERSION}\\n]";
        let ended = self.ask(&[
            "-q",
            "--qf",
            LINE,
            "--whatprovides",
            "--",
            capability.as_str(),
        ])?;
        if ended.code != Some(0) {
            return Err(failed(&format!("rpm: {}", ended.error_text())));
        }
        parsed(&ended.out, "unreadable-provides")
    }
}
