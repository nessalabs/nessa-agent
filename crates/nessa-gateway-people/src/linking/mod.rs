mod conversations;
mod link;
mod refusals;
mod visits;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_auth::{application::org_link::LinkRefusal, application::org_link::OrgLink as Linked};
use nessa_auth::{application::ports::AccessError, application::ports::Clock};
use nessa_auth::{domain::OrganizationId, domain::OwnerRef, domain::PrincipalId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{
    GuestsDial, GuestsGetKey, GuestsHangUp, OrganizationGetLink, OrganizationLink,
    OrganizationProveGateway, OrganizationUnlink,
};
use nessa_gateway_frame::{Refused, Routes};
use nessa_product_values::SharedRefusal;

pub type LinkDecision<'a> =
    Box<dyn FnOnce(Option<&Linked>) -> Result<Linked, NotLinked> + Send + 'a>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotLinked {
    Refused(LinkRefusal),
    HeldLinkUnreadable,
    OutcomeUnknown,
}

pub struct LinkAndShares {
    pub link: Linked,
    pub shared_with: Vec<OwnerRef>,
    pub complete: bool,
}

#[async_trait]
pub trait OrgLinkKeeper: Send + Sync {
    async fn current(&self) -> Result<Option<Linked>, AccessError>;

    async fn with_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> Result<Option<LinkAndShares>, AccessError>;

    async fn link(
        &self,
        decide: LinkDecision<'_>,
        by: &PrincipalId,
        at_ms: u64,
    ) -> Result<Linked, NotLinked>;

    async fn unlink(&self, by: &PrincipalId, at_ms: u64) -> Result<usize, AccessError>;
}

pub trait GatewayProver: Send + Sync {
    fn prove(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        proved_at_ms: u64,
    ) -> Option<[u8; 64]>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitRefusal {
    NotLinked,
    NotTheLinker,
    Capacity,
    Unavailable,
    Statement(StatementRefusal),
}

#[async_trait]
pub trait GuestVisits: Send + Sync {
    async fn key(&self, caller: &PrincipalId) -> Result<DeviceKey, VisitRefusal>;

    async fn dial(
        &self,
        caller: &PrincipalId,
        gateway: DeviceKey,
        statement: String,
    ) -> Result<String, VisitRefusal>;

    async fn hang_up(&self, caller: &PrincipalId, gateway: &DeviceKey) -> Result<(), VisitRefusal>;

    async fn link_may_have_changed(&self);
}

pub struct ThisGateway {
    pub key: DeviceKey,
    pub prover: Arc<dyn GatewayProver>,
    pub guests: Arc<GuestRoster>,
}

pub struct LinkingArea {
    pub links: Option<Arc<dyn OrgLinkKeeper>>,
    pub this_gateway: Option<ThisGateway>,
    pub visits: Option<Arc<dyn GuestVisits>>,
    pub clock: Arc<dyn Clock>,
}

impl LinkingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<OrganizationLink, _>(&area)
            .on::<OrganizationUnlink, _>(&area)
            .on::<OrganizationGetLink, _>(&area)
            .on::<OrganizationProveGateway, _>(&area)
            .on::<GuestsGetKey, _>(&area)
            .on::<GuestsDial, _>(&area)
            .on::<GuestsHangUp, _>(&area)
    }
}

fn well_formed<T, E>(value: Option<T>) -> Result<T, Refused<E>> {
    value.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}
