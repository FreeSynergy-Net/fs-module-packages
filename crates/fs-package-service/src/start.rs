//! What the module tells the shell of every module service about its start.
//!
//! Pattern: Factory Method (`DoorStart::doors`) over the one [`build`](crate::build).

use std::io;

use fs_kernel_service_shell::{About, DoorStart, ModuleName, ModuleService};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, ReadsAt, ServerIdentity, Start};

use crate::core::PackagesCore;
use crate::neighbour::reads_at;

/// The module packages as a service. It has no sample and never starts without an owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct PackagesModule;

impl ModuleService for PackagesModule {
    fn module(&self) -> ModuleName {
        ModuleName::new("packages")
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-package-service", env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About("Serves what is installed here and the install jobs.")
    }
}

impl DoorStart for PackagesModule {
    type Doors = Guarded<Handled<PackagesCore>>;

    fn reads_at(&self) -> Vec<ReadsAt> {
        reads_at()
    }

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        crate::build(start).await
    }
}
