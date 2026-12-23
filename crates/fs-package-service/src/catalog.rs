//! Pattern: Registry as data - the files the module ships, its packed words among them. The list is generated
//! (by the packer of the release tool, from `texts/`; `data/catalog.rs`).

use fs_rpc::CatalogFile;

/// The files of an installed module.
pub(crate) const FILES: &[CatalogFile] = &include!("../data/catalog.rs");
