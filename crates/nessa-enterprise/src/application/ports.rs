use crate::domain::{
    Actor, AuditEntry, Change, EnterpriseId, EnterpriseRecord, EnterpriseView, HeldMark, InviteId,
    Permission, PersonId, Refusal, Revision,
};
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;

pub trait EnterprisePolicyEvaluator: Send + Sync {
    fn evaluate(&self, actor: &Actor, change: &Change, record: &EnterpriseRecord) -> bool;
}

pub trait EnterpriseIdSource: Send + Sync {
    fn person_id(&self) -> PersonId;
    fn enterprise_id(&self) -> EnterpriseId;
    fn invite_id(&self) -> InviteId;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreAnswer {
    Committed(Revision),
    Unchanged,
    Conflict,
    Refused(Refusal),
    UnknownEnterprise,
    Unavailable,
}

pub struct StoreFacts<'a> {
    pub actor: &'a Actor,
    pub permission: Permission,
    pub now_ms: u64,
}

#[async_trait]
pub trait EnterpriseStore: Send + Sync {
    async fn read(&self, enterprise: &EnterpriseId) -> Option<EnterpriseRecord>;

    async fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId>;

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer;

    async fn audit(&self, enterprise: &EnterpriseId) -> Vec<AuditEntry>;

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> Option<EnterpriseRecord>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ViewAnswer {
    View(Box<EnterpriseView>),
    NotModified,
    NotHeld,
}

#[async_trait]
pub trait EnterpriseFeed: Send + Sync {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> ViewAnswer;
}
