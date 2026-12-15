//! The way to the module catalog: the contract's `Offers` over the read links a composition root handed to this module.
//!
//! Pattern: Proxy (the shared [`Router`] as one [`Dispatch`]) under the contract's Adapter `ByLink`. Without a read
//! link the router serves no kind and every offer is refused "unreachable": nothing is installed. Nothing here dials.

use std::rc::Rc;

use fs_interfaces::module::{Applied, Page, PageQuery, Refusal};
use fs_interfaces::object::{Command, Dispatch, Node, Reply, Router, TreeAsk};
use fs_kernel_catalogs::software::{ByLink, OfferRefusal, Offers};
use fs_types::contract_name::KindName;

struct Neighbours(Rc<Router>);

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

/// What the caller of a command is told when there is no offer: the one place of these words.
pub(crate) fn no_offer(why: &OfferRefusal) -> Refusal {
    match why {
        OfferRefusal::Unknown => {
            Refusal::from_wire("unknown-record", 404, "catalog-offer-unknown", None)
        }
        OfferRefusal::NotRead => Refusal::from_wire("not-ready", 503, "catalog-not-read", None),
        OfferRefusal::Broken(_) => {
            Refusal::from_wire("rejected", 409, "catalog-offer-broken", None)
        }
        _ => Refusal::from_wire("unsupported", 501, "catalog-offer-unreachable", None),
    }
}
