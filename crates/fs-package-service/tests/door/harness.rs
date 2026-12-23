//! Pattern: Test fixture - the module behind its real door over the pretended machine.

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_catalogs::software::Offers;
use fs_kernel_interfaces::object::Dispatch;
use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_kernel_way::Caller;
use fs_objects::{OpenOptions, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{Desk, DeskParts, PackagesCore, Records};
use fs_rpc::handled::Handled;
use fs_rpc::{ActorOfConnection, Guarded, Start, own_user_id};

use crate::me;
use crate::world::{Check, Machine, Net, World};

pub fn run(
    world: &World,
    offers: Rc<dyn Offers>,
    actor: impl ActorOfConnection + 'static,
    test: impl AsyncFnOnce(Box<dyn Dispatch>),
) {
    connections(world, offers, actor, async |connect| test(connect()).await);
}

/// The door of the module; every call of `connect` is a connection of its own, which ends when it is dropped.
pub fn connections(
    world: &World,
    offers: Rc<dyn Offers>,
    actor: impl ActorOfConnection + 'static,
    test: impl AsyncFnOnce(&dyn Fn() -> Box<dyn Dispatch>),
) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let options = OpenOptions::default().with_owner(me());
        let store = TursoStore::open_with(dir.path().join("p.db"), options)
            .await
            .unwrap();
        let shelf = Shelf::new(ShelfLimits::default());
        let mut fetch: Registry<dyn Fetch> = Registry::new();
        fetch.register(Box::new(Net(world.clone()))).unwrap();
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(Check(world.clone()))).unwrap();
        let desk = Desk::new(DeskParts {
            records: Records::new(Arc::new(store)),
            systems: vec![Arc::new(Machine::new(world, &shelf))],
            fetch,
            verifiers: Arc::new(verifiers),
            shelf,
            folder: dir.path().to_owned(),
        })
        .unwrap();
        let start = Start::new(data_dir(&dir.path().join("data")), actor).with_owner(me());
        let core = Handled::new(
            PackagesCore::new(desk, offers, me(), start.underway())
                .with_names(Rc::new(world.clone())),
        )
        .unwrap();
        let door = Guarded::new(core, start.ports().unwrap());
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let connect = || -> Box<dyn Dispatch> {
            let seat = door.ports().seat(&caller, None).map(Rc::new);
            Box::new(door.linked(seat))
        };
        test(&connect).await;
    });
}

/// The private data folder of a test (made on the spot, as the program makes its own).
fn data_dir(path: &std::path::Path) -> fs_rpc::PrivateDataDir {
    fs_rpc::PrivateDataDir::prepare(path).expect("a private folder")
}
