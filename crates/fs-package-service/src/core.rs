//! The packages module behind `fs_rpc::Guarded`: the forms of `pages.rs`, the commands of `catalog/commands.json`.
//!
//! Pattern: Strategy (the `Parts` of one module for `fs_rpc::handled::Handled`). Rights are the answer of
//! `OwnerOnly`, asked and enforced by the door. Deviation: nothing is taken back by the door (a revert would install
//! past the gates), so `command_of` names nothing; no change feed.

#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_catalogs::software::Offers;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_kernel_interfaces::object::{ConditionMaker, Handlers, Registry};
use fs_kernel_module::{CommandKind, ModuleCatalog, declaration};
use fs_kernel_rights::OwnerOnly;
use fs_kernel_service_kit::forms::FormTable;
use fs_kernel_service_kit::refusal::refusal_of;
use fs_kernel_types::{PersonRef, Utc};
use fs_rpc::Underway;
use fs_rpc::handled::Parts;

use crate::desk::Desk;
use crate::handlers::handlers;
use crate::listing::{NoNames, OfferNames};
use crate::pages::Drawn;

/// The declaration file of the module.
pub(crate) const COMMANDS: &str = include_str!("../../../catalog/commands.json");

/// What one command works on.
#[derive(Clone)]
pub struct Unit {
    pub(crate) desk: Arc<Desk>,
    pub(crate) offers: Rc<dyn Offers>,
    pub(crate) underway: Underway,
}

/// The module packages.
pub struct PackagesCore {
    desk: Arc<Desk>,
    offers: Rc<dyn Offers>,
    names: Rc<dyn OfferNames>,
    rules: OwnerOnly,
    declared: Declaration,
    commands: Handlers<Unit>,
    forms: FormTable<Box<dyn Drawn>>,
    underway: Underway,
}

impl PackagesCore {
    /// The module of `owner` over its desk and the offers of the module catalog.
    ///
    /// # Panics
    /// Only if the compiled-in declaration is broken, which a test holds.
    #[must_use]
    pub fn new(
        desk: Arc<Desk>,
        offers: Rc<dyn Offers>,
        owner: PersonRef,
        underway: Underway,
    ) -> Self {
        let commands = ModuleCatalog::parse(COMMANDS)
            .expect("the embedded commands.json reads")
            .declared_commands(|_| CommandKind::Record);
        Self {
            desk,
            offers,
            names: Rc::new(NoNames),
            rules: OwnerOnly::new(owner),
            declared: declaration(&commands).expect("the embedded commands.json is complete"),
            commands: handlers(),
            forms: crate::pages::forms(),
            underway,
        }
    }
}

impl PackagesCore {
    /// The same module that also lists the packages of the catalog it finds on the system outside this module (the
    /// names of every offer). Without it the installed list shows the records of the module alone.
    #[must_use]
    pub fn with_names(mut self, names: Rc<dyn OfferNames>) -> Self {
        self.names = names;
        self
    }
}

impl ModuleRead for PackagesCore {
    fn level(&self) -> u32 {
        2
    }

    #[allow(clippy::unnecessary_literal_bound)] // the trait ties it to `self`
    fn provider(&self) -> &str {
        "packages"
    }

    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    fn filters(&self, _: &str) -> Option<&Registry<dyn ConditionMaker>> {
        None
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        let drawn = self.forms.served(&query.form).map_err(|p| refusal_of(&p))?;
        drawn
            .page(
                &self.desk,
                self.offers.as_ref(),
                self.names.as_ref(),
                cx,
                &query,
            )
            .await
    }

    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        Err(Refusal::from_wire(
            "unsupported",
            501,
            "no file field",
            None,
        ))
    }

    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _: ChangeFeed) {}
}

impl Parts for PackagesCore {
    type Unit = Unit;

    fn handlers(&self) -> &Handlers<Unit> {
        &self.commands
    }

    fn unit(&self, _: &Context) -> Unit {
        Unit {
            desk: self.desk.clone(),
            offers: self.offers.clone(),
            underway: self.underway.clone(),
        }
    }

    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::from_wire(
            "not-revertible",
            422,
            "run the command again",
            None,
        ))
    }

    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
