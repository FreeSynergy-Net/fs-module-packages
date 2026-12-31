//! Pattern: Adapter – the object host as the keeper of the installed record: the port's one call becomes `create` (the first install of
//! a package) or `update` (a later one, one generation higher) of the kind `package-owner`, with the stamp of the caller passed through.
//!
//! The adapter has no fake in it and does not depend on the feature `dev-fakes`: it takes any [`ObjectHost`] that serves the kind. How a
//! host is opened (a store, the sheet of the packages module) is the business of the composition root.

use std::sync::Arc;

use fs_core_objects_host::ObjectHost;
use fs_door_client::Verified;
use tokio::runtime::Runtime;

use crate::installed_programs::{
    InstalledProgram, InstalledPrograms, NOT_INSTALLED, ProgramRefusal, RECORD_UNREADABLE,
    program_of_record,
};
use crate::program_read::ProgramFact;
use crate::record::{InstalledFacts, KIND, PACKAGE_KIND, RecordPort, RecordRefused};

/// The most records of the kind a page of the search for the earlier record holds (the host cuts it to its own ceiling).
const PAGE: usize = 100;

/// The record port over an object host.
pub struct HostRecords {
    host: Arc<ObjectHost>,
    runtime: Arc<Runtime>,
    now: fn() -> i64,
}

impl HostRecords {
    /// A keeper over `host`, driven by `runtime` (the runtime the host was opened in, so its store keeps the thread it was made for);
    /// `now` gives the time in milliseconds since 1970 for the log of a write.
    #[must_use]
    pub fn new(host: Arc<ObjectHost>, runtime: Arc<Runtime>, now: fn() -> i64) -> Self {
        Self { host, runtime, now }
    }

    /// The live record of `package` the person of `call` owns: its id, revision and generation.
    async fn earlier(
        &self,
        call: &Verified,
        package: &str,
    ) -> Result<Option<(fs_core_value::ObjectId, u64, u64)>, RecordRefused> {
        let mut after = None;
        loop {
            let page = self
                .host
                .list(KIND, call, after.as_ref(), PAGE)
                .await
                .map_err(|no| refused(&no))?;
            if let Some(row) = page.records.iter().find(|row| row.name == package) {
                let generation = row
                    .values
                    .iter()
                    .find(|(name, _)| name == "generation")
                    .and_then(|(_, text)| text.parse().ok())
                    .unwrap_or(0);
                return Ok(Some((row.id, row.revision, generation)));
            }
            if page.next.is_none() {
                return Ok(None);
            }
            after = page.next;
        }
    }
}

impl InstalledPrograms for HostRecords {
    fn installed_program(
        &self,
        call: &Verified,
        program: &str,
    ) -> Result<InstalledProgram, ProgramRefusal> {
        let package = format!("fs-{program}");
        let unreadable = ProgramRefusal(RECORD_UNREADABLE);
        self.runtime.block_on(async {
            let mut after = None;
            loop {
                let page = self
                    .host
                    .list(KIND, call, after.as_ref(), PAGE)
                    .await
                    .map_err(|_| unreadable)?;
                if let Some(row) = page.records.iter().find(|row| row.name == package) {
                    return program_of_record(&row.values);
                }
                if page.next.is_none() {
                    return Err(ProgramRefusal(NOT_INSTALLED));
                }
                after = page.next;
            }
        })
    }
}

impl RecordPort for HostRecords {
    fn installed(&self, call: &Verified, facts: &InstalledFacts<'_>) -> Result<(), RecordRefused> {
        // the person's own stamp, fit for a write: a stamp that is not, is declined here as everywhere
        let grant = call.write().map_err(|_| RecordRefused {
            code: "writes-stopped".to_owned(),
        })?;
        let now = (self.now)();
        self.runtime.block_on(async {
            let earlier = self.earlier(call, facts.package).await?;
            let generation = earlier.map_or(1, |(_, _, last)| last.saturating_add(1));
            let given = fields(facts, generation);
            match earlier {
                None => self.host.create(KIND, &given, &grant, now).await.map(drop),
                Some((id, revision, _)) => self
                    .host
                    .update(KIND, id, revision, &given, &grant, now)
                    .await
                    .map(drop),
            }
            .map_err(|no| refused(&no))
        })
    }
}

fn fields(facts: &InstalledFacts<'_>, generation: u64) -> Vec<(String, String)> {
    [
        ("title", facts.package.to_owned()),
        ("kind", PACKAGE_KIND.to_owned()),
        ("package", facts.package.to_owned()),
        ("generation", generation.to_string()),
        ("installed", "1".to_owned()),
        ("version", facts.version.to_owned()),
        ("digest", facts.digest.to_owned()),
    ]
    .into_iter()
    .chain(program_fields(facts.program))
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

/// The program part of the record: a read program file gives its frontends, module needs and file digest; a word gives only the word (the
/// start refuses such a record). The host binary name is not here yet: the program file has no field for it (card).
fn program_fields(program: &ProgramFact) -> Vec<(&'static str, String)> {
    match program {
        ProgramFact::Read {
            frontends,
            modules,
            sha256,
        } => vec![
            ("program", "read".to_owned()),
            ("program-frontends", frontends.clone()),
            ("program-modules", modules.clone()),
            ("program-sha256", sha256.clone()),
        ],
        ProgramFact::Word(word) => vec![("program", (*word).to_owned())],
    }
}

fn refused(no: &fs_core_objects_host::Refusal) -> RecordRefused {
    RecordRefused {
        code: no.code().to_owned(),
    }
}
