//! Pattern: Adapter – the one place where an offer of the catalog (`fs-kernel-catalogs`) becomes the [`OfferView`] the
//! gates of `fs-package` read, and where what the gates name becomes a catalog name again. The gates know nothing of
//! the catalog crate; this module is the whole bridge, nothing else converts.

use std::cmp::Ordering;
use std::sync::Arc;

use fs_kernel_catalogs::software::{
    Artifact, MirrorState as Held, Offer, PackageName, Release, TargetId, VersionOrder,
};
use fs_kernel_registry::Keyed;
use fs_package::view::{
    self, FileView, MirrorState, MirrorView, Name, ReleaseView, SignatureView, Target,
};
use fs_package::{Floor, Machine, OfferView, Reason, ReleaseOrder, Stop};

/// The view of an offer, or `catalog-offer-broken` when a fact does not fit the bounds of the view (the offer then is not
/// installed: the closed answer, never a cut offer).
pub(crate) fn of(offer: &Offer) -> Result<OfferView, Stop> {
    let unreadable = |_| Reason::new("catalog-offer-broken");
    let fact = |key: &str| offer.properties.get(key);
    let mut view = OfferView::new(name(&offer.name).map_err(unreadable)?);
    if let Some(kind) = fact("fs:kind") {
        view = view.with_kind(kind).map_err(unreadable)?;
    }
    if let Some(wanted) = fact("fs:min-store") {
        view = view.with_min_store(wanted).map_err(unreadable)?;
    }
    for released in &offer.releases {
        let mut release = ReleaseView::new(view_release(&released.version).map_err(unreadable)?);
        for artifact in &released.artifacts {
            release = release
                .with_file(file(artifact).map_err(unreadable)?)
                .map_err(unreadable)?;
        }
        view = view.with_release(release).map_err(unreadable)?;
    }
    Ok(view)
}

fn file(artifact: &Artifact) -> Result<FileView, view::ViewError> {
    let cell = &artifact.cell;
    let mut file = FileView::new(
        name(&cell.package)?,
        view_release(&cell.version)?,
        Target::parse(&cell.target.to_string())?,
        artifact.digest.clone(),
        artifact.size,
    );
    if let Some(signature) = &artifact.signature {
        file = file.signed(SignatureView::new(
            signature.kind.clone(),
            signature.url.as_deref(),
        )?);
    }
    for mirror in &artifact.mirrors {
        let state = match mirror.state {
            Held::Live => MirrorState::Live,
            Held::Pending => MirrorState::Pending,
            Held::Rejected => MirrorState::Rejected,
        };
        file = file.with_mirror(MirrorView::new(&mirror.url, state)?)?;
    }
    Ok(file)
}

fn name(name: &PackageName) -> Result<Name, view::ViewError> {
    Name::new(name.as_str())
}

pub(crate) fn view_release(release: &Release) -> Result<view::Release, view::ViewError> {
    view::Release::new(release.as_str())
}

/// This machine, from the targets of the system object. A target the view does not take (it cannot happen: the rules
/// are the same) is left out, which can only make the machine take fewer files.
pub(crate) fn machine(targets: &[TargetId]) -> Machine {
    Machine::new(
        targets
            .iter()
            .filter_map(|t| Target::parse(&t.to_string()).ok())
            .collect(),
    )
}

/// The floor of an update: nothing at or below `has`, in the order the catalog named. `None` when `has` is no release.
pub(crate) fn floor(has: &Release, by: Arc<dyn VersionOrder>) -> Option<Floor> {
    Some(Floor::new(view_release(has).ok()?, Arc::new(Placed(by))))
}

/// The catalog's order seen from the gates.
struct Placed(Arc<dyn VersionOrder>);

impl Keyed for Placed {
    fn key(&self) -> &str {
        self.0.key()
    }
}

impl ReleaseOrder for Placed {
    fn compare(&self, a: &view::Release, b: &view::Release) -> Ordering {
        match (back(a), back(b)) {
            (Some(a), Some(b)) => self.0.compare(&a, &b),
            _ => a.as_str().cmp(b.as_str()),
        }
    }

    fn place(&self, a: &view::Release, b: &view::Release) -> Option<Ordering> {
        self.0.place(&back(a)?, &back(b)?)
    }
}

fn back(release: &view::Release) -> Option<Release> {
    Release::new(release.as_str())
}

/// The release of the gates for a release of the catalog.
pub(crate) fn view_of(release: &Release) -> Result<view::Release, Stop> {
    view_release(release).map_err(|_| Reason::new("catalog-offer-broken"))
}

/// The catalog's release of a version the gates named.
pub(crate) fn release_of(release: &view::Release) -> Result<Release, Stop> {
    back(release).ok_or_else(|| Reason::new("catalog-offer-broken"))
}

/// The catalog's name of a package the gates named.
pub(crate) fn package_of(name: &Name) -> Result<PackageName, Stop> {
    PackageName::new(name.as_str()).ok_or_else(|| Reason::new("catalog-offer-broken"))
}
