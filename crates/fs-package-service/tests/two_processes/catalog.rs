//! The catalog's side of the test: its fake file source, its owner, the service around the real core and door, and the
//! child process that runs it.
//!
//! Pattern: Test double (the file source) + Adapter (the released catalog door as a module service of 0.7).

use std::io;
use std::path::Path;
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::Arc;

use fs_catalog_appstream::AppStreamCollection;
use fs_catalog_service::{CatalogCore, Reading, door};
use fs_interfaces::module::Value;
use fs_interfaces::object::{Dispatch, Keyed};
use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_catalogs::{Exchange, Fetched, Source, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_signing::Digest;
use fs_module_catalog::{Accepted, Expiry, HeldFloor};
use fs_objects::{OpenOptions, TursoStore};
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use crate::world::{self, NAME, SIGNATURE, World};
use crate::{CHILD, DEP, READ, SOURCE};

struct Trust;

impl Keyed for Trust {
    fn key(&self) -> &'static str {
        "fake"
    }
}

impl SourceTrust for Trust {
    fn check(&self, _: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        Err(TrustRefusal::Unsigned)
    }
}

/// One component of the file: two copies, so the tree has mirrors.
fn component(name: &str, kind: &str, requires: &str) -> String {
    let bytes = World::file(name, "1.0.0");
    format!(
        r#"<component type="desktop-application"><id>{name}</id><name>{name}</name><summary>s</summary>{requires}<releases><release version="1.0.0"><artifacts><artifact type="binary" platform="x86_64-linux-gnu" fs-format="rpm" fs-signature="{SIGNATURE}"><location>https://example.org/{name}/1.0.0</location><location>https://mirror.example.org/{name}/1.0.0</location><checksum type="sha256">{}</checksum><size type="download">{}</size></artifact></artifacts></release></releases><custom><value key="fs:kind">{kind}</value></custom></component>"#,
        Digest::of(&bytes).as_str(),
        bytes.len()
    )
}

/// The catalog file: `tool` requires one component.
pub(super) struct File;

impl Reading for File {
    fn read(&self, _: &Source, _: HeldFloor) -> Result<Accepted, String> {
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><components version="1.0" origin="t" fs-serial="1">{}{}</components>"#,
            component(
                NAME,
                "program",
                &format!("<requires><id>{DEP}</id></requires>")
            ),
            component(DEP, "component", ""),
        );
        let vouched = Vouched::by(&Trust, 1, Digest::of(text.as_bytes()));
        let reading = AppStreamCollection::new()
            .read(text.as_bytes(), &vouched)
            .map_err(|e| format!("{e:?}"))?;
        Ok(Accepted {
            entries: reading.entries,
            skipped: reading.skipped,
            vouched: vec![vouched],
            unhashed: None,
            expires: Expiry::default(),
        })
    }

    fn kept(&self, _: &Source, _: HeldFloor) -> Result<Accepted, String> {
        Err("nothing kept".to_owned())
    }
}

pub(super) fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

pub(super) struct Me;

impl LocalOwner for Me {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Ok(me())
    }
}

pub(super) async fn store(path: &Path) -> Arc<TursoStore> {
    let options = OpenOptions::default().with_owner(me());
    Arc::new(TursoStore::open_with(path, options).await.unwrap())
}

/// The module catalog behind the door the released service builds, on fs-rpc 0.7.
pub(super) struct CatalogProcess {
    pub(super) read: bool,
}

impl fs_kernel_service_shell_07::ModuleService for CatalogProcess {
    fn module(&self) -> fs_kernel_service_shell_07::ModuleName {
        fs_kernel_service_shell_07::ModuleName::new("catalog")
    }

    fn identity(&self) -> fs_rpc_07::ServerIdentity {
        fs_rpc_07::ServerIdentity::new("fs-catalog-service", "0.10.1")
    }
}

impl fs_kernel_service_shell_07::DoorStart for CatalogProcess {
    type Doors = fs_rpc_07::Guarded<fs_rpc_07::handled::Handled<CatalogCore>>;

    async fn doors(&self, start: &fs_rpc_07::Start) -> io::Result<Self::Doors> {
        let records = fs_catalog_service::Records::new(store(&start.data().join("c.db")).await);
        let core = CatalogCore::new(records, Arc::new(File), me(), start.underway());
        let catalog = door(core, start.ports()?).await?;
        if self.read {
            let caller = fs_rpc_07::Caller::new(fs_rpc_07::own_user_id().expect("a user"), None);
            let owner = catalog.linked(catalog.ports().seat(&caller, None).map(Rc::new));
            let mut refresh = world::command_of("CatalogSource", "source.refresh");
            refresh.what.args = vec![Value::new("id", SOURCE)];
            owner
                .send(refresh)
                .await
                .map_err(|no| io::Error::other(format!("refresh: {}", no.detail())))?;
        }
        Ok(catalog)
    }
}

/// The running child; ended when dropped.
pub(super) struct Neighbour(Child);

impl Drop for Neighbour {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn neighbour(folder: &Path, read: bool) -> Neighbour {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["catalog_process", "--exact", "--nocapture"])
        .env(CHILD, folder)
        .env("XDG_RUNTIME_DIR", folder);
    if read {
        child.env(READ, "1");
    }
    Neighbour(child.spawn().unwrap())
}
