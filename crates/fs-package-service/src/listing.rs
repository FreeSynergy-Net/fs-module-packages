//! The names of the packages the catalog offers: the one thing the installer's page needs that [`Offers`] cannot say
//! (it answers for ONE named package).
//!
//! Pattern: Role Interface + Null Object + Adapter (over the read link, the page of the offers, never a command). Read
//! again at every call, nothing is kept.

use std::future::Future;
use std::pin::Pin;

use fs_kernel_catalogs::SourceId;
use fs_kernel_catalogs::software::{
    OFFER_FORM, OFFER_KIND, OfferField, OfferPart, OfferRefusal, PackageName, TreeProblem,
};
use fs_kernel_interfaces::module::{PageQuery, RecordView};
use fs_kernel_interfaces::object::{Dispatch as _, Keyed as _};
use fs_kernel_types::{CheckedName as _, KindName};

use crate::neighbour::Neighbours;

/// The most pages of the catalog that are read for the names; more is refused, never cut.
const MOST_PAGES: usize = 8;
/// The most records of one page that is asked for.
const PAGE: u32 = 1000;
/// What the catalog says for a package it does not hold at all.
const NOT_READ: &str = "not-ready";

/// One offered package and the source whose offer it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The package.
    pub package: PackageName,
    /// The source of the offer; the first enabled one that holds the package.
    pub source: SourceId,
}

/// The answer of [`OfferNames`]: a boxed local future, like the replies of the link standard.
pub type NamesReply<'a> = Pin<Box<dyn Future<Output = Result<Vec<Listed>, OfferRefusal>> + 'a>>;

/// Pattern: Role Interface - every package the catalog offers, once.
pub trait OfferNames {
    /// The offered packages, in the order of the catalog.
    ///
    /// # Errors
    /// [`OfferRefusal`]: the catalog is not read yet, or there is no way to it.
    fn names(&self) -> NamesReply<'_>;
}

/// Pattern: Null Object - no way to a catalog: there are no names.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoNames;

impl OfferNames for NoNames {
    fn names(&self) -> NamesReply<'_> {
        Box::pin(std::future::ready(Err(OfferRefusal::Unreachable)))
    }
}

/// The text of the field `field` of a record.
fn said(record: &RecordView, field: OfferField) -> Option<&str> {
    let found = record.values.iter().find(|v| v.path == field.as_str());
    found.map(|v| v.text.as_str())
}

/// The offers among the records of a page, each package once (the first record names the source).
fn offers_in(records: &[RecordView], into: &mut Vec<Listed>) {
    for record in records {
        if said(record, OfferField::PART) != Some(OfferPart::OFFER.as_str()) {
            continue;
        }
        let (Some(name), Some(source)) = (
            said(record, OfferField::NAME),
            said(record, OfferField::SOURCE),
        ) else {
            continue;
        };
        let Some(package) = PackageName::new(name).filter(|p| p.as_str() == name) else {
            continue;
        };
        if !into.iter().any(|l| l.package == package) {
            into.push(Listed {
                package,
                source: SourceId(source.to_owned()),
            });
        }
    }
}

/// Pattern: Adapter - [`OfferNames`] over the read link: pages of the offer form, followed by their cursor.
pub(crate) struct ByLinkNames(pub(crate) Neighbours);

impl OfferNames for ByLinkNames {
    fn names(&self) -> NamesReply<'_> {
        Box::pin(async move {
            let kind = KindName::parse(OFFER_KIND).map_err(|_| OfferRefusal::Unreachable)?;
            let mut all = Vec::new();
            let mut cursor = String::new();
            for _ in 0..MOST_PAGES {
                let mut query = PageQuery::default();
                OFFER_FORM.clone_into(&mut query.form);
                query.cursor.clone_from(&cursor);
                query.limit = PAGE;
                let page = self.0.page(&kind, query).await.map_err(|no| {
                    if no.kind().key() == NOT_READ {
                        OfferRefusal::NotRead
                    } else {
                        OfferRefusal::Unreachable
                    }
                })?;
                offers_in(&page.records, &mut all);
                if page.next.is_empty() {
                    return Ok(all);
                }
                cursor = page.next;
            }
            Err(OfferRefusal::Broken(TreeProblem::Incomplete))
        })
    }
}
