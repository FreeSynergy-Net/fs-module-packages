//! The maker of the packages module for a program that links it in.
//!
//! Pattern: Abstract Factory (`fs_rpc::Maker`, key = provider id) over the one [`build`](crate::build). It needs
//! `person` (the owner of the start value) and `catalog`, of which it reads the published offers and nothing else.

use std::io;
use std::pin::Pin;
use std::sync::LazyLock;

use fs_interfaces::object::Keyed;
use fs_kernel_catalogs::software::OFFER_KIND;
use fs_kernel_rights::KindSet;
use fs_rpc::{CatalogFile, Made, Maker, Start};
use fs_types::{CheckedName, KindName};

/// What is read at the neighbours.
static READS: LazyLock<KindSet> = LazyLock::new(|| {
    KindSet::of([KindName::parse(OFFER_KIND).expect("the kind of the contract is a name")])
});

const CATALOG: &[CatalogFile] = &[
    CatalogFile::new("commands.json", crate::core::COMMANDS.as_bytes()),
    CatalogFile::new("forms.json", include_bytes!("../data/forms.json")),
    CatalogFile::new("types.bin", include_bytes!("../data/types.bin")),
];

/// The maker of the module `packages`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PackagesMaker;

/// The entry point every linked module has at its lib root.
#[must_use]
pub fn maker() -> Box<dyn Maker> {
    Box::new(PackagesMaker)
}

impl Keyed for PackagesMaker {
    fn key(&self) -> &'static str {
        "packages"
    }
}

impl Maker for PackagesMaker {
    fn needs(&self) -> &[&str] {
        &["person", "catalog"]
    }

    fn reads(&self) -> &KindSet {
        &READS
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        CATALOG
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let made: Box<dyn Made> = Box::new(crate::build(&start).await?);
            Ok(made)
        })
    }
}
