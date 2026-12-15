//! Pattern: Repository - what the module installed and its jobs, as `ActivityStreams` 2 objects in `fs-objects`.

use std::sync::Arc;

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::software::{PackageName, Provenance, Release, TrustName};
use fs_kernel_catalogs::{Seen, SourceId};
use fs_kernel_service_kit::refusal::{refusal_of, step_reused};
use fs_kernel_signing::Digest;
use fs_objects::{By, Envelope, Outcome, Query, Store, StoredObject, TursoStore, Write};
use fs_types::{BasicValue as _, PersonRef};
use serde_json::json;

use crate::jobs::{Job, JobId, Progress};

const PACKAGE: &str = "fs:InstalledPackage";
const JOB: &str = "fs:PackageJob";
const MEDIA_TYPE: &str = "application/activity+json";
/// A list that reaches this is refused, never cut.
const MOST: usize = 5000;
/// Finished jobs that are kept.
const KEPT_JOBS: usize = 100;

fn broken(why: impl std::fmt::Display) -> Refusal {
    Refusal::from_wire("internal", 500, &why.to_string(), None)
}

/// What the module installed: the facts of the install, not a claim about the system today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Installed {
    pub(crate) name: PackageName,
    pub(crate) version: Release,
    /// The key of the OS object that has it.
    pub(crate) backend: String,
    pub(crate) digest: Digest,
    /// Fingerprint of the key that signed the file.
    pub(crate) signer: String,
    /// The catalog source it came from: an update asks that one only.
    pub(crate) source: SourceId,
}

/// The records over one store.
#[derive(Clone)]
pub struct Records {
    store: Arc<TursoStore>,
}

impl Records {
    /// Over an opened store.
    #[must_use]
    pub fn new(store: Arc<TursoStore>) -> Self {
        Self { store }
    }

    async fn of_type(&self, kind: &str) -> Result<Vec<StoredObject>, Refusal> {
        let mut query = Query::default();
        query.object_type = Some(kind.to_owned());
        let mut found = Store::query(&*self.store, &query).await.map_err(broken)?;
        if found.len() >= MOST {
            return Err(broken("too many records"));
        }
        found.sort_by(|a, b| a.envelope.name.cmp(&b.envelope.name));
        Ok(found)
    }

    async fn object_of(&self, kind: &str, name: &str) -> Result<Option<StoredObject>, Refusal> {
        let all = self.of_type(kind).await?;
        Ok(all.into_iter().find(|o| o.envelope.name == name))
    }

    async fn write(&self, by: &PersonRef, write: Write) -> Result<(), Refusal> {
        let by = By::new(by.id.canonical(), by.clone());
        match Store::write_by(&*self.store, &by, vec![write])
            .await
            .map_err(broken)?
        {
            Outcome::Done(_) => Ok(()),
            _ => Err(Refusal::from_wire(
                "conflict",
                409,
                "changed meanwhile",
                None,
            )),
        }
    }

    async fn put(
        &self,
        by: &PersonRef,
        kind: &str,
        name: &str,
        content: serde_json::Value,
    ) -> Result<(), Refusal> {
        let old = self.object_of(kind, name).await?;
        let mut envelope = Envelope::new(kind, name);
        let expect = old.as_ref().map(|o| o.rev);
        if let Some(old) = old {
            envelope.id = old.envelope.id;
        }
        let object = StoredObject::new(envelope, MEDIA_TYPE, content);
        self.write(by, Write::Put { object, expect }).await
    }

    async fn delete(&self, by: &PersonRef, object: StoredObject) -> Result<(), Refusal> {
        let write = Write::Delete {
            id: object.envelope.id,
            expect: Some(object.rev),
        };
        self.write(by, write).await
    }

    /// Everything the module installed. A record that cannot be read fails the list; nothing is left out silently.
    pub(crate) async fn installed(&self) -> Result<Vec<Installed>, Refusal> {
        self.of_type(PACKAGE).await?.iter().map(package).collect()
    }

    /// The record of one package.
    pub(crate) async fn of(&self, name: &PackageName) -> Result<Option<Installed>, Refusal> {
        let found = self.object_of(PACKAGE, name.as_str()).await?;
        found.as_ref().map(package).transpose()
    }

    pub(crate) async fn keep(&self, by: &PersonRef, it: &Installed) -> Result<(), Refusal> {
        let content = json!({
            "type": PACKAGE,
            "name": it.name.as_str(),
            "fs:version": it.version.as_str(),
            "fs:backend": it.backend,
            "fs:digest": it.digest.as_str(),
            "fs:signer": it.signer,
            "fs:source": it.source.0,
        });
        self.put(by, PACKAGE, it.name.as_str(), content).await
    }

    pub(crate) async fn forget(&self, by: &PersonRef, name: &PackageName) -> Result<(), Refusal> {
        match self.object_of(PACKAGE, name.as_str()).await? {
            Some(old) => self.delete(by, old).await,
            None => Ok(()),
        }
    }

    pub(crate) async fn jobs(&self) -> Result<Vec<Job>, Refusal> {
        self.of_type(JOB).await?.iter().map(job).collect()
    }

    pub(crate) async fn note(&self, by: &PersonRef, it: &Job) -> Result<(), Refusal> {
        self.put(by, JOB, &it.id.0, job_content(it)).await
    }

    /// Writes a new job, once per step of `by` (the step and the job are one transaction, so it holds across a
    /// restart). `Some`: the step already opened that job and nothing was written.
    ///
    /// # Errors
    /// The step belongs to another request, or its job is no longer kept; `internal`.
    pub(crate) async fn open(&self, by: &By, it: &Job) -> Result<Option<JobId>, Refusal> {
        let envelope = Envelope::new(JOB, &it.id.0);
        let object = StoredObject::new(envelope, MEDIA_TYPE, job_content(it));
        let write = Write::Put {
            object,
            expect: None,
        };
        match Store::write_by(&*self.store, by, vec![write])
            .await
            .map_err(broken)?
        {
            Outcome::Done(done) if done.replayed => {
                let all = self.of_type(JOB).await?;
                let old = all.iter().find(|o| o.envelope.id == done.head.object);
                let old = old.ok_or_else(|| {
                    Refusal::from_wire("conflict", 409, "this step already ran", None)
                })?;
                Ok(Some(job(old)?.id))
            }
            Outcome::Done(_) => Ok(None),
            Outcome::StepReused { .. } => Err(refusal_of(&step_reused())),
            _ => Err(Refusal::from_wire(
                "conflict",
                409,
                "changed meanwhile",
                None,
            )),
        }
    }

    /// Drops the oldest finished jobs beyond the number kept (job names sort by their time).
    pub(crate) async fn prune(&self, by: &PersonRef) -> Result<(), Refusal> {
        let finished: Vec<StoredObject> = self
            .of_type(JOB)
            .await?
            .into_iter()
            .filter(|o| o.content["fs:state"] != Progress::Running.word())
            .collect();
        let over = finished.len().saturating_sub(KEPT_JOBS);
        for old in finished.into_iter().take(over) {
            self.delete(by, old).await?;
        }
        Ok(())
    }

    /// At the start: a job that still says "running" has no one working on it.
    pub(crate) async fn interrupt(&self, by: &PersonRef) -> Result<(), Refusal> {
        for mut one in self.jobs().await? {
            if one.progress == Progress::Running {
                one.progress = Progress::Failed("interrupted".to_owned());
                self.note(by, &one).await?;
            }
        }
        Ok(())
    }
}

/// A job as its `ActivityStreams` 2 object.
fn job_content(it: &Job) -> serde_json::Value {
    let mut content = json!({
        "type": JOB,
        "name": it.id.0,
        "fs:package": it.package.as_str(),
        "fs:command": it.command,
        "fs:state": it.progress.word(),
        "fs:reason": it.progress.reason(),
    });
    if let Some(from) = &it.from {
        let vouched: Vec<&str> = from.vouched().iter().map(TrustName::as_str).collect();
        content["fs:from"] = json!({
            "fs:source": from.source().0,
            "fs:serial": from.accepted().serial,
            "fs:catalog": from.accepted().digest.as_str(),
            "fs:vouched": vouched,
        });
    }
    content
}

fn text<'a>(object: &'a StoredObject, key: &str) -> Result<&'a str, Refusal> {
    object.content[key]
        .as_str()
        .ok_or_else(|| broken(format!("a record without {key}")))
}

fn named(object: &StoredObject, key: &str) -> Result<PackageName, Refusal> {
    PackageName::new(text(object, key)?).ok_or_else(|| broken("a record with a bad package name"))
}

fn package(object: &StoredObject) -> Result<Installed, Refusal> {
    Ok(Installed {
        name: named(object, "name")?,
        version: Release::new(text(object, "fs:version")?)
            .ok_or_else(|| broken("a record with a bad version"))?,
        backend: text(object, "fs:backend")?.to_owned(),
        digest: Digest::parse(text(object, "fs:digest")?)
            .map_err(|_| broken("a record with a bad digest"))?,
        signer: text(object, "fs:signer")?.to_owned(),
        source: SourceId(text(object, "fs:source")?.to_owned()),
    })
}

fn job(object: &StoredObject) -> Result<Job, Refusal> {
    Ok(Job {
        id: JobId(text(object, "name")?.to_owned()),
        package: named(object, "fs:package")?,
        command: text(object, "fs:command")?.to_owned(),
        progress: Progress::read(text(object, "fs:state")?, text(object, "fs:reason")?),
        from: object.content.get("fs:from").map(provenance).transpose()?,
    })
}

fn provenance(from: &serde_json::Value) -> Result<Provenance, Refusal> {
    let bad = || broken("a job with a bad provenance");
    let text = |key: &str| from[key].as_str().ok_or_else(bad);
    let names = from["fs:vouched"].as_array().ok_or_else(bad)?;
    let vouched = names
        .iter()
        .map(|n| n.as_str().and_then(TrustName::new).ok_or_else(bad))
        .collect::<Result<Vec<_>, _>>()?;
    let accepted = Seen {
        serial: from["fs:serial"].as_u64().ok_or_else(bad)?,
        digest: Digest::parse(text("fs:catalog")?).map_err(|_| bad())?,
    };
    let source = SourceId(text("fs:source")?.to_owned());
    Ok(Provenance::new(source, accepted, vouched))
}
