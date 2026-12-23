//! A small catalog of fixed in-memory data, as far as the packages module asks of it: the offer of a package by name and
//! by source over the read link (`SoftwareOffer`, form `offer@1.0.0`). It answers over the PUBLIC interface only
//! (`Link`, `Dispatch`, the offer tree of the catalogs contract); nothing of the catalog module's inside is used.
//!
//! Which source answers, as the catalog says it: `<package>/<source>` is that source's offer; `<package>` is the one of
//! the first enabled source in list order that holds it; an enabled source that is not read yet stops the search.
//!
//! Pattern: Test double (Fake) behind the contract's Adapter `ByLink`.

use std::sync::Mutex;

use fs_catalog_appstream::AppStreamCollection;
use fs_kernel_catalogs::software::{
    OFFER_FORM, OFFER_KIND, Offer, OfferId, OfferRef, Offered, OrderKey, Provenance,
    REFUSED_NOT_READ, REFUSED_UNKNOWN, TrustName,
};
use fs_kernel_catalogs::{Exchange, Fetched, Seen, SourceId, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{Command, Dispatch, Keyed, Link, Node, Reply, TreeAsk};
use fs_kernel_signing::Digest;
use fs_kernel_types::{CheckedName as _, KindName};

use crate::world::{NAME, SIGNATURE, World};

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

/// One source: its place in the list, whether it is on, and the file it holds (serial and the one version of `tool`).
struct Source {
    id: String,
    enabled: bool,
    file: Option<(u64, &'static str)>,
}

/// The catalog; its sources in list order.
pub struct FakeCatalog(Mutex<Vec<Source>>);

fn refused(word: &str, status: u16) -> Refusal {
    Refusal::from_wire(word, status, word, None)
}

/// The offer of `tool` in this version, read from a catalog file text as the catalog reads it.
fn offered(source: &str, serial: u64, version: &str) -> Offered {
    let bytes = World::file(NAME, version);
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><components version="1.0" origin="t" fs-serial="{serial}"><component type="desktop-application"><id>{NAME}</id><name>{NAME}</name><summary>s</summary><releases><release version="{version}"><artifacts><artifact type="binary" platform="x86_64-linux-gnu" fs-format="rpm" fs-signature="{SIGNATURE}"><location>https://example.org/{NAME}/{version}</location><checksum type="sha256">{}</checksum><size type="download">{}</size></artifact></artifacts></release></releases><custom><value key="fs:kind">program</value></custom></component></components>"#,
        Digest::of(&bytes).as_str(),
        bytes.len()
    );
    let digest = Digest::of(text.as_bytes());
    let vouched = Vouched::by(&Trust, serial, digest.clone());
    let reading = AppStreamCollection::new()
        .read(text.as_bytes(), &vouched)
        .expect("the fixed file reads");
    let mut offer = reading
        .entries
        .iter()
        .find_map(|e| e.as_any().downcast_ref::<Offer>())
        .expect("one offer")
        .clone();
    // The tree takes no empty destination of a copy: "none" is written `-` (the file here names none).
    let files = offer.releases.iter_mut().flat_map(|r| &mut r.artifacts);
    for copy in files.flat_map(|a| &mut a.mirrors) {
        if copy.destination.0.is_empty() {
            "-".clone_into(&mut copy.destination.0);
        }
    }
    let names = vec![TrustName::of(&vouched).expect("a named trust")];
    let from = Provenance::new(SourceId(source.to_owned()), Seen { serial, digest }, names);
    Offered::new(offer, OrderKey::new("appstream").expect("a name"), from)
}

impl FakeCatalog {
    /// One source, `id`, on and not read.
    pub fn new(id: &str) -> Self {
        let this = Self(Mutex::new(Vec::new()));
        this.add(id);
        this
    }

    /// A source at the end of the list, on and not read.
    pub fn add(&self, id: &str) {
        let (id, enabled, file) = (id.to_owned(), true, None);
        self.0.lock().unwrap().push(Source { id, enabled, file });
    }

    pub fn enable(&self, id: &str, on: bool) {
        let mut all = self.0.lock().unwrap();
        all.iter_mut().find(|s| s.id == id).unwrap().enabled = on;
    }

    /// The source now holds the file of this serial, with `tool` in this version.
    pub fn publish(&self, id: &str, serial: u64, version: &'static str) {
        let mut all = self.0.lock().unwrap();
        all.iter_mut().find(|s| s.id == id).unwrap().file = Some((serial, version));
    }

    fn answer(&self, asked: &OfferRef) -> Result<Offered, Refusal> {
        if asked.package().as_str() != NAME {
            return Err(refused(REFUSED_UNKNOWN, 404));
        }
        let all = self.0.lock().unwrap();
        let serve = |s: &Source| match s.file {
            Some((serial, version)) => Ok(offered(&s.id, serial, version)),
            None => Err(refused(REFUSED_NOT_READ, 503)),
        };
        let unknown = || refused(REFUSED_UNKNOWN, 404);
        match asked.source() {
            Some(source) => serve(all.iter().find(|s| s.id == source.0).ok_or_else(unknown)?),
            // The first enabled source in list order; one that is not read stops the search (it might hold the package).
            None => serve(all.iter().find(|s| s.enabled).ok_or_else(unknown)?),
        }
    }
}

impl Keyed for FakeCatalog {
    fn key(&self) -> &'static str {
        "catalog"
    }
}

impl Link for FakeCatalog {
    fn kinds(&self) -> Vec<KindName> {
        vec![KindName::parse(OFFER_KIND).unwrap()]
    }
}

impl Dispatch for FakeCatalog {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        Box::pin(async { Err(refused("unsupported", 501)) })
    }

    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(refused("unsupported", 501)) })
    }

    fn tree(&self, ask: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async move {
            assert_eq!(ask.form, OFFER_FORM);
            let id = OfferId::new(&ask.root);
            let asked = id.asked().ok_or_else(|| refused(REFUSED_UNKNOWN, 404))?;
            Ok(self.answer(&asked)?.to_node(&id))
        })
    }
}

/// The same catalog behind the link, while the test keeps its handle to change it.
pub struct Shared(pub std::sync::Arc<FakeCatalog>);

impl Keyed for Shared {
    fn key(&self) -> &'static str {
        "catalog"
    }
}

impl Link for Shared {
    fn kinds(&self) -> Vec<KindName> {
        self.0.kinds()
    }
}

impl Dispatch for Shared {
    fn send(&self, command: Command) -> Reply<'_, Applied> {
        self.0.send(command)
    }

    fn page<'a>(&'a self, kind: &'a KindName, query: PageQuery) -> Reply<'a, Page> {
        self.0.page(kind, query)
    }

    fn tree(&self, ask: TreeAsk) -> Reply<'_, Node> {
        self.0.tree(ask)
    }
}
