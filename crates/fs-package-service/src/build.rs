//! The one build of the module, for the service binary and for a program that links it in.
//!
//! Pattern: Factory Method over the shell's start value (`fs_rpc::Start`); the composition of the objects.

use std::io;
use std::path::Path;
use std::sync::Arc;

use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_kernel_types::PersonRef;
use fs_objects::{OpenOptions, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_rpc::PrivateDataDir;
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Start};
use fs_signing_openpgp::{OpenPgpDetached, TrustedKeys};

use crate::core::PackagesCore;
use crate::desk::{Desk, Parts};
use crate::https::Https;
use crate::neighbour::{offer_names_of, offers_of};
use crate::records::Records;
use crate::rpm::RpmSystem;
use crate::system::{fitting, this_host};

fn other(why: impl std::fmt::Debug) -> io::Error {
    io::Error::other(format!("{why:?}"))
}

/// The desk of the real machine in `data` (a checked folder).
async fn desk(data: &Path, owner: &PersonRef) -> io::Result<Arc<Desk>> {
    let options = OpenOptions::default().with_owner(owner.clone());
    let store = TursoStore::open_with(data.join("packages.db"), options)
        .await
        .map_err(other)?;
    let records = Records::new(Arc::new(store));
    records.interrupt(owner).await.map_err(other)?;
    let downloads = PrivateDataDir::prepare(&data.join("downloads"))?
        .path()
        .to_path_buf();
    let handed = PrivateDataDir::prepare(&data.join("rpm"))?
        .path()
        .to_path_buf();
    let shelf = Shelf::new(ShelfLimits::default());
    let mut fetch: Registry<dyn Fetch> = Registry::new();
    fetch.register(Box::new(Https::default())).map_err(other)?;
    let mut verifiers: Registry<dyn Verifier> = Registry::new();
    verifiers
        .register(Box::new(OpenPgpDetached::new(TrustedKeys::builtin())))
        .map_err(other)?;
    // A new package system is one more object in this list.
    let systems = fitting(
        vec![Arc::new(RpmSystem::new(&handed, Arc::new(shelf.clone())))],
        &this_host(),
    );
    Desk::new(Parts {
        records,
        systems,
        fetch,
        verifiers: Arc::new(verifiers),
        shelf,
        folder: downloads,
    })
    .map_err(other)
}

/// The module behind its door. Without an owner there is none.
///
/// # Errors
/// No owner, an unsafe data folder, or a store that does not open.
pub async fn build(start: &Start) -> io::Result<Guarded<Handled<PackagesCore>>> {
    let door_ports = start.ports()?;
    let owner = start
        .owner()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no owner"))?;
    let data = start.data().path().to_path_buf();
    let desk = desk(&data, owner).await?;
    let parts = PackagesCore::new(
        desk,
        offers_of(start.neighbours()),
        owner.clone(),
        start.underway(),
    )
    .with_names(offer_names_of(start.neighbours()));
    let core = Handled::new(parts).map_err(|r| io::Error::other(r.detail()))?;
    Ok(Guarded::new(core, door_ports))
}
