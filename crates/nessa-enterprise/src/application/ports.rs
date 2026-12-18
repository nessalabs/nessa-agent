use crate::domain::{
    Actor, AuditEntry, AuditNumber, AuthorityAppend, AuthorityHistory, AuthorityRotation, Change,
    EnterpriseId, EnterpriseRecord, EnterpriseView, HeldMark, ImpossibleAuthorityAudit, InviteId,
    Operator, Permission, PersonId, PinnedKeys, Refusal, Revision, SignedRotation, ViewApplied,
    SIGNATURE_BYTES,
};
use async_trait::async_trait;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::OrganizationId;
use nessa_deployment::application::Initiator;

pub trait EnterprisePolicyEvaluator: Send + Sync {
    fn evaluate(&self, actor: &Actor, change: &Change, record: &EnterpriseRecord) -> bool;
    fn may_view(
        &self,
        actor: &Actor,
        organization: &OrganizationId,
        record: &EnterpriseRecord,
    ) -> bool;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoreUnavailable;

pub type StoreRead<T> = Result<T, StoreUnavailable>;

pub struct StoreFacts<'a> {
    pub actor: &'a Actor,
    pub permission: Permission,
}

#[async_trait]
pub trait EnterpriseStore: Send + Sync {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer;

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>>;

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>>;

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer;

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>>;

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ViewAnswer {
    View(Box<EnterpriseView>),
    NotModified,
    NotHeld,
    Unavailable,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignedView {
    pub view: Box<EnterpriseView>,
    pub signature: [u8; SIGNATURE_BYTES],
    pub rotations: Vec<SignedRotation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignerFault {
    Unavailable,
    Damaged,
}

#[async_trait]
pub trait EnterpriseSigner: Send + Sync {
    async fn sign(&self, view: EnterpriseView) -> Result<SignedView, SignerFault>;
    async fn current_key(&self) -> Result<DeviceKey, SignerFault>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Received {
    pub pinned: PinnedKeys,
    pub rotated: Vec<AuthorityRotation>,
    pub view: ViewApplied,
}

pub trait SignedViewCheck: Send + Sync {
    fn receive(
        &self,
        held: Option<&EnterpriseView>,
        signed: &SignedView,
        pinned: &PinnedKeys,
    ) -> Received;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuditAppended {
    Appended(Vec<AuditNumber>),
    Refused(ImpossibleAuthorityAudit),
    Deposed,
    Unavailable,
}

#[async_trait]
pub trait AuthorityAudit: Send + Sync {
    async fn append(&self, appends: Vec<AuthorityAppend>) -> AuditAppended;

    async fn read(&self) -> StoreRead<AuthorityHistory>;
}

pub fn operator_of(initiator: &Initiator) -> Operator {
    Operator::named(initiator.as_str())
}
