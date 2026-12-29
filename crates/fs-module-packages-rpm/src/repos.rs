//! The repository guard of an install run: which of the switched-off repositories `dnf` knows.
//!
//! Pattern: Guard - `dnf` refuses a run that switches off a repository it does not know, so before an install it is asked (as the
//! person, never root) which repositories it lists; only listed ids are named. When it cannot be asked, nothing is installed.
//! Written with AI help (Claude Sonnet 5.5).

use fs_core_os::{OsRefusal as Refusal, RepoId};

use crate::rpm::{Rpm, failed};

impl Rpm {
    /// The ids of the list of the host that `dnf repolist --all` names (first word of a line). An empty list asks nothing. A query
    /// that cannot be run or ends with anything but 0 is `repositories-unknown`: no run as root follows.
    pub(crate) fn known_off(&self) -> Result<Vec<RepoId>, Refusal> {
        if self.off.is_empty() {
            return Ok(Vec::new());
        }
        let tool = self.dnf_tool()?;
        let program = tool
            .identity()
            .path()
            .to_str()
            .ok_or_else(|| failed("repositories-unknown: tool path"))?;
        let ended = self.ask_of(program, &["repolist", "--all"])?;
        if ended.code != Some(0) {
            return Err(failed(&format!(
                "repositories-unknown: {}",
                ended.error_text()
            )));
        }
        let listed = |id: &RepoId| {
            ended
                .out
                .lines()
                .any(|l| l.split_whitespace().next() == Some(id.as_str()))
        };
        Ok(self.off.iter().filter(|id| listed(id)).cloned().collect())
    }
}
