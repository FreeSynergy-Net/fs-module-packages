//! Pattern: Data Mapper - a job to and from its `ActivityStreams` 2 form.

use fs_kernel_catalogs::software::{Provenance, TrustName};
use fs_kernel_catalogs::{Seen, SourceId};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_signing::Digest;
use fs_objects::StoredObject;
use serde_json::json;

use crate::jobs::{Job, JobId, Progress};
use crate::records::{JOB, broken, named, names, names_content, text};

/// A job as its `ActivityStreams` 2 object.
pub(crate) fn job_content(it: &Job) -> serde_json::Value {
    let mut content = json!({
        "type": JOB,
        "name": it.id.0,
        "fs:package": it.package.as_str(),
        "fs:command": it.command,
        "fs:state": it.progress.word(),
        "fs:reason": it.progress.reason(),
        "fs:with": names_content(&it.with),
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

pub(crate) fn job(object: &StoredObject) -> Result<Job, Refusal> {
    Ok(Job {
        id: JobId(text(object, "name")?.to_owned()),
        package: named(object, "fs:package")?,
        command: text(object, "fs:command")?.to_owned(),
        progress: Progress::read(text(object, "fs:state")?, text(object, "fs:reason")?),
        from: object.content.get("fs:from").map(provenance).transpose()?,
        with: names(object, "fs:with")?,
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
