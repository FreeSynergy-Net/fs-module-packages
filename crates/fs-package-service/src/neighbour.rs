//! The way to the module catalog: the contract's `Offers` over the read links a composition root handed to this module.
//!
//! Pattern: Proxy (the shared [`Router`] as one [`Dispatch`]) under the contract's Adapter `ByLink`. Without a read
//! link the router serves no kind and every offer is refused "unreachable": nothing is installed. Nothing here dials.
//! What is read at the neighbour is declared HERE once, for a linked program ([`fs_rpc::Maker::reads`]) and for the
//! service of its own (`DoorStart::reads_at`).

use std::rc::Rc;
use std::sync::LazyLock;

use crate::listing::{ByLinkNames, OfferNames};
use fs_kernel_catalogs::software::{ByLink, OFFER_KIND, OfferRefusal, Offers};
use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{Command, Dispatch, Node, Reply, Router, TreeAsk};
use fs_kernel_types::{CheckedName as _, KindName, ProviderName};
use fs_rpc::{KindSet, ReadsAt};

/// The module the offers are read from.
pub(crate) const NEIGHBOUR: &str = "catalog";

/// What is read there: the published offers and nothing else.
pub(crate) static READS: LazyLock<KindSet> = LazyLock::new(|| {
    KindSet::of([KindName::parse(OFFER_KIND).expect("the kind of the contract is a name")])
});

/// The same, as the module of its own declares it to its shell.
pub(crate) fn reads_at() -> Vec<ReadsAt> {
    let module = ProviderName::parse(NEIGHBOUR).expect("a module name");
    vec![ReadsAt::new(module, READS.clone())]
}

pub(crate) struct Neighbours(Rc<Router>);

impl Dispatch for Neighbours {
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

/// The offers behind these links.
#[must_use]
pub fn offers_of(links: Rc<Router>) -> Rc<dyn Offers> {
    Rc::new(ByLink::new(Neighbours(links)))
}

/// The names of every package the catalog offers behind these links (for the list of what is installed outside).
#[must_use]
pub fn offer_names_of(links: Rc<Router>) -> Rc<dyn OfferNames> {
    Rc::new(ByLinkNames(Neighbours(links)))
}

/// The word of a way the offer failed: the code of a command's refusal and of the sentence on the page
/// (`packages.why.<word>`). The three a person can tell apart: the catalog is not running or does not answer, it has
/// not been read yet, it holds no such package.
pub(crate) fn word(why: &OfferRefusal) -> &'static str {
    match why {
        OfferRefusal::Unknown => "catalog-offer-unknown",
        OfferRefusal::NotRead => "catalog-not-read",
        OfferRefusal::Broken(_) => "catalog-offer-broken",
        _ => "catalog-offer-unreachable",
    }
}

/// What the caller of a command is told when there is no offer: the one place of these words.
pub(crate) fn no_offer(why: &OfferRefusal) -> Refusal {
    let (problem, status) = match why {
        OfferRefusal::Unknown => ("unknown-record", 404),
        OfferRefusal::NotRead => ("not-ready", 503),
        OfferRefusal::Broken(_) => ("rejected", 409),
        _ => ("unsupported", 501),
    };
    Refusal::from_wire(problem, status, word(why), None)
}
