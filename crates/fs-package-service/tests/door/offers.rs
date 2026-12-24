//! Pattern: Test double - the offers of the pretended catalog, the program and the entries beside it.

use super::entries::required;
use super::{NAME, SIGNATURE, TARGET, World};
use fs_kernel_catalogs::software::{
    Artifact, Cell, DestinationId, Mirror, MirrorState, Offer, OfferRef, OfferRefusal, OfferReply,
    Offered, Offers, OrderKey, Provenance, Release, Released, SignatureRef, TargetId, TrustName,
};
use fs_kernel_catalogs::{Line, Seen, SourceId};
use fs_kernel_signing::{Digest, SignatureKind};
use fs_package_service::{Listed, NamesReply, OfferNames};

impl Offers for World {
    fn offer<'a>(&'a self, asked: &'a OfferRef) -> OfferReply<'a> {
        let name = asked.package();
        let mut state = self.get();
        state.reads += 1;
        if let Some((from, version)) = state.changes_at
            && state.reads >= from
        {
            version.clone_into(&mut state.offered);
        }
        if let Some((from, more)) = state.wants_more_at
            && state.reads >= from
            && !state.wants.iter().any(|w| w.0 == more)
        {
            state.wants.push((more, None));
        }
        let root = name.as_str() == NAME;
        let other = state.others.get(name.as_str());
        let elsewhere = other.is_some_and(|o| o.elsewhere) && asked.source().is_some();
        if !root && (other.is_none() || elsewhere) {
            return Box::pin(std::future::ready(Err(OfferRefusal::Unknown)));
        }
        let wrote = other.map_or(state.offered.as_str(), |o| o.version);
        let version = Release::new(wrote).unwrap();
        let bytes = Self::file(name.as_str(), wrote);
        let artifact = Artifact {
            cell: Cell {
                package: name.clone(),
                version: version.clone(),
                target: TargetId::parse(TARGET).unwrap(),
            },
            digest: Digest::of(&bytes),
            size: bytes.len() as u64,
            installed_size: None,
            signature: Some(SignatureRef {
                kind: SignatureKind::new(SignatureKind::OPENPGP_DETACHED).unwrap(),
                url: Some(SIGNATURE.to_owned()),
            }),
            mirrors: vec![Mirror {
                destination: DestinationId(String::new()),
                url: format!("https://example.org/{}/{wrote}", name.as_str()),
                state: MirrorState::Live,
            }],
        };
        let mut release = Released::new(version);
        release.artifacts = if other.is_some_and(|o| o.no_file) {
            Vec::new()
        } else {
            vec![artifact]
        };
        let mut offer = Offer::new(name.clone(), Line::default());
        offer.releases = vec![release];
        if state.older_first && other.is_none() {
            offer
                .releases
                .insert(0, Released::new(Release::new("0.1.0").unwrap()));
        }
        if let Some(other) = other {
            offer.requires = other.wants.iter().map(required).collect();
            offer
                .properties
                .insert("fs:kind".to_owned(), other.kind.to_owned());
        } else {
            offer.requires = state.wants.iter().map(required).collect();
        }
        if root && state.requires {
            offer
                .properties
                .insert("requires/id".to_owned(), "other".to_owned());
        }
        let source = SourceId("reference".to_owned());
        let accepted = Seen {
            serial: 1,
            digest: Digest::of(b"catalog"),
        };
        let vouched = vec![TrustName::new("test").unwrap()];
        let from = Provenance::new(source, accepted, vouched);
        let offered = Offered::new(offer, OrderKey::new("appstream").unwrap(), from);
        Box::pin(std::future::ready(Ok(offered)))
    }
}

/// The names of the pretended catalog: the program and the entries beside it, all from one source.
impl OfferNames for World {
    fn names(&self) -> NamesReply<'_> {
        let state = self.get();
        let mut all = vec![NAME.to_owned()];
        all.extend(state.others.keys().map(|k| (*k).to_owned()));
        let listed = all
            .iter()
            .map(|name| Listed {
                package: fs_kernel_catalogs::software::PackageName::new(name).unwrap(),
                source: SourceId("reference".to_owned()),
            })
            .collect();
        Box::pin(std::future::ready(Ok(listed)))
    }
}
