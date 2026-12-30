//! The offers of a closure row: several offers by id, each with its bytes and the detached signature of a chosen key.
//!
//! Pattern: Test Double (fake) – a source of many offers; no catalog, no feed folder.

use std::collections::BTreeMap;

use fs_core_value::Digest;
use fs_operator_signature_openpgp::testkeys::{SignedSecretKey, sign};
use fs_package::OfferView;
use fs_package::view::{Name, Release};
use fs_package_core_service::ports::OfferSource;

use super::{offer_of, tar_of};

/// One offer of the source: the offer, its bytes and their detached signature.
pub struct Entry {
    offer: OfferView,
    bytes: Vec<u8>,
    signature: Vec<u8>,
}

/// The offers of a row by id.
#[derive(Default)]
pub struct Offers(BTreeMap<String, Entry>);

impl Offers {
    /// One more offer `id` that requires `requires`, its bytes signed by `signer`; `digest` replaces the right hash when given.
    pub fn with(
        self,
        id: &str,
        requires: &[&str],
        signer: &SignedSecretKey,
        digest: Option<Digest>,
    ) -> Self {
        let bytes = tar_of(&[(&format!("share/{id}"), id)]);
        let offer = requires
            .iter()
            .fold(offer_of(id, None, &bytes, digest), |offer, wanted| {
                offer.with_requirement(Name::new(wanted).unwrap()).unwrap()
            });
        let signature = sign(signer, &bytes, &[fs_package::PURPOSE]);
        self.entry(offer, bytes, signature)
    }

    /// One more offer as it is, with its bytes and their detached signature.
    pub fn entry(mut self, offer: OfferView, bytes: Vec<u8>, signature: Vec<u8>) -> Self {
        let id = offer.name.as_str().to_owned();
        self.0.insert(
            id,
            Entry {
                offer,
                bytes,
                signature,
            },
        );
        self
    }
}

impl OfferSource for Offers {
    fn offer(&self, name: &str) -> Option<OfferView> {
        self.0.get(name).map(|entry| entry.offer.clone())
    }

    fn bytes(&self, name: &Name, _: &Release) -> Option<Vec<u8>> {
        self.0.get(name.as_str()).map(|entry| entry.bytes.clone())
    }

    fn signature(&self, name: &Name, _: &Release) -> Option<Vec<u8>> {
        self.0
            .get(name.as_str())
            .map(|entry| entry.signature.clone())
    }
}
