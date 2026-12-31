mod candidates;
mod changing;
mod conversations;
mod offers;
mod reading;
mod refusals;
mod wire;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupAdmin;
use nessa_auth::application::ports::{AccessAdmission, Clock};
use nessa_auth::application::resource_shares::SharedKind;
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_contract_people::methods::{
    SharesGetCandidates, SharesList, SharesListReceived, SharesListSessions, SharesRevoke,
    SharesSet,
};
use nessa_contract_people::shapes::SharesListSessionsResult;
use nessa_conversation::application::{
    OrgQualifiedShareSubject, ReceivedCursor, ResourceShare, ShareAnswer, ShareAsk, SharedTarget,
    SharedWork,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;

use crate::groups::WhoReaches;
pub use offers::EnterpriseOffers;
use refusals::FromShares;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShared {
    Invalid,
    NotFound,
    Changed,
    Full,
    Unavailable,
}

pub type Eligible<'a> = Pin<Box<dyn Future<Output = Result<bool, NotShared>> + Send + 'a>>;

#[async_trait]
pub trait WorkShares: Send + Sync {
    async fn linked_organization(&self) -> Result<Option<OrganizationId>, NotShared>;

    fn is_active(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
    ) -> Result<bool, NotShared>;

    async fn change(
        &self,
        caller: &Caller,
        request: String,
        ask: ShareAsk,
        now_ms: u64,
        eligible: Eligible<'_>,
    ) -> Result<ShareAnswer, NotShared>;

    async fn on(
        &self,
        caller: &Caller,
        kind: SharedKind,
        id: String,
    ) -> Result<Vec<ResourceShare>, NotShared>;

    async fn received(
        &self,
        caller: &Caller,
        person: &PrincipalId,
        after: Option<ReceivedCursor>,
    ) -> Result<Vec<ResourceShare>, NotShared>;

    async fn work(&self, target: &SharedTarget) -> Result<Option<SharedWork>, NotShared>;

    async fn any_live(
        &self,
        organization: &OrganizationId,
        subjects: &[OwnerRef],
        now_ms: u64,
    ) -> Result<bool, NotShared>;

    async fn subjects_elsewhere(
        &self,
        organization: &OrganizationId,
        now_ms: u64,
    ) -> Result<Vec<OrgQualifiedShareSubject>, NotShared>;
}

#[async_trait]
pub trait SharedChats: Send + Sync {
    async fn in_project(
        &self,
        caller: &Caller,
        project: &str,
    ) -> Result<SharesListSessionsResult, NotShared>;
}

pub struct SharingArea {
    pub shares: Option<Arc<dyn WorkShares>>,
    pub chats: Option<Arc<dyn SharedChats>>,
    pub groups: Arc<dyn GroupAdmin>,
    pub admission: Option<Arc<dyn AccessAdmission>>,
    pub offers: Option<Arc<EnterpriseOffers>>,
    pub clock: Arc<dyn Clock>,
    pub reaches: Option<Arc<dyn WhoReaches>>,
}

impl SharingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SharesSet, _>(&area)
            .on::<SharesRevoke, _>(&area)
            .on::<SharesList, _>(&area)
            .on::<SharesListReceived, _>(&area)
            .on::<SharesListSessions, _>(&area)
            .on::<SharesGetCandidates, _>(&area)
    }

    fn shares<E: FromShares>(&self) -> Result<&dyn WorkShares, Refused<E>> {
        let shares = self.shares.as_deref();
        shares.ok_or(Refused::nothing_done(E::UNAVAILABLE))
    }
}

fn acts_for(caller: &Caller) -> &PrincipalId {
    match caller.admitted_as() {
        AdmittedAs::App { person, .. } => person,
        AdmittedAs::Owner
        | AdmittedAs::Grant { .. }
        | AdmittedAs::Share { .. }
        | AdmittedAs::Visitor { .. } => caller.principal(),
    }
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
