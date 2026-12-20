use crate::application::calls::{AdminChange, Answer, ErrorCode};
use crate::domain::{
    Acceptance, Actor, AuditEntry, AuditNumber, AuthorityAppend, AuthorityHistory,
    AuthorityRotation, Binding, Change, EnterpriseId, EnterpriseRecord, EnterpriseView, HeldMark,
    ImpossibleAuthorityAudit, InviteId, InviteRef, InviteToken, Milliseconds, Operator, Permission,
    PersonId, PinnedKeys, Refusal, Revision, SignedRotation, VerifiedEmail, ViewApplied,
    VisitorAdmitFacts, VisitorCallFacts, VisitorShareGrantFacts, VisitorVouchFacts,
    SIGNATURE_BYTES,
};
use async_trait::async_trait;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_deployment_core::Initiator;
use nessa_types::http_origin::HttpOrigin;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VisitorDecision {
    Allow,
    Deny(String),
}

pub trait VisitorPolicyEvaluator: Send + Sync {
    fn evaluate_vouch(&self, facts: &VisitorVouchFacts) -> VisitorDecision;
    fn evaluate_admit(&self, facts: &VisitorAdmitFacts) -> VisitorDecision;
    fn evaluate_refresh(&self, facts: &VisitorAdmitFacts) -> VisitorDecision;
    fn evaluate_call(&self, facts: &VisitorCallFacts) -> VisitorDecision;
    fn evaluate_share_grant(&self, facts: &VisitorShareGrantFacts) -> VisitorDecision;
}

pub trait EnterprisePolicyEvaluator: Send + Sync {
    fn evaluate(&self, actor: &Actor, change: &Change, record: &EnterpriseRecord) -> bool;
    fn may_view(
        &self,
        actor: &Actor,
        organization: &OrganizationId,
        record: &EnterpriseRecord,
    ) -> bool;
    fn may_list_people(&self, actor: &Actor, record: &EnterpriseRecord) -> bool;
    fn may_list_invites(&self, person: &PersonId, view: &EnterpriseView) -> bool;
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

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>>;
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedAnswer {
    View(Box<SignedView>),
    NotModified,
    NotHeld,
    Unreachable,
}

#[async_trait]
pub trait AuthorityFeed: Send + Sync {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyAnswer {
    Committed,
    Unchanged,
    Refused(Refusal),
    Busy,
    Unreachable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OrgBindAnswer {
    Bound {
        person: PersonId,
        revision: Revision,
    },
    Refused(Refusal),
    Busy,
    Unreachable,
}

#[async_trait]
pub trait AuthorityApply: Send + Sync {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer;

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> OrgBindAnswer;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JoinAnswer {
    Joined {
        enterprise: EnterpriseId,
        revision: Revision,
    },
    Refused(Refusal),
    Busy,
    Unreachable,
}

#[async_trait]
pub trait JoinTarget: Send + Sync {
    async fn join(&self, acceptance: Acceptance) -> JoinAnswer;
}

pub fn feed_answer(answer: Answer) -> FeedAnswer {
    match answer {
        Answer::View(signed) => FeedAnswer::View(Box::new(signed)),
        Answer::NotModified => FeedAnswer::NotModified,
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            ..
        } => FeedAnswer::NotHeld,
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => {
            tracing::warn!(code = refusal.as_str(), "enterprise feed refused");
            FeedAnswer::Unreachable
        }
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(code = "unauthenticated", "enterprise feed unauthenticated");
            FeedAnswer::Unreachable
        }
        Answer::Error { .. }
        | Answer::Committed(_)
        | Answer::Invited { .. }
        | Answer::Unchanged
        | Answer::Bound { .. }
        | Answer::People(_) => FeedAnswer::Unreachable,
    }
}

pub fn apply_answer(answer: Answer) -> ApplyAnswer {
    match answer {
        Answer::Committed(_) => ApplyAnswer::Committed,
        Answer::Unchanged => ApplyAnswer::Unchanged,
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => ApplyAnswer::Refused(refusal),
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(code = "unauthenticated", "enterprise apply unauthenticated");
            ApplyAnswer::Refused(Refusal::NotPermitted)
        }
        Answer::Error {
            code: ErrorCode::Conflict | ErrorCode::Busy,
            ..
        } => ApplyAnswer::Busy,
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            ..
        } => ApplyAnswer::Refused(Refusal::NotJoined),
        Answer::Error { .. }
        | Answer::View(_)
        | Answer::NotModified
        | Answer::Invited { .. }
        | Answer::Bound { .. }
        | Answer::People(_) => ApplyAnswer::Unreachable,
    }
}

pub fn bind_answer(answer: Answer) -> OrgBindAnswer {
    match answer {
        Answer::Bound { person, revision } => OrgBindAnswer::Bound { person, revision },
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => OrgBindAnswer::Refused(refusal),
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(code = "unauthenticated", "enterprise bind unauthenticated");
            OrgBindAnswer::Refused(Refusal::NotPermitted)
        }
        Answer::Error {
            code: ErrorCode::Conflict | ErrorCode::Busy,
            ..
        } => OrgBindAnswer::Busy,
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            ..
        } => OrgBindAnswer::Refused(Refusal::NotJoined),
        Answer::Error { .. }
        | Answer::View(_)
        | Answer::NotModified
        | Answer::Committed(_)
        | Answer::Invited { .. }
        | Answer::Unchanged
        | Answer::People(_) => OrgBindAnswer::Unreachable,
    }
}

pub fn organization_call(
    organization: &OrganizationId,
    change: Change,
) -> Option<crate::application::Call> {
    use crate::application::Call;
    match change {
        Change::Publish { publication } => Some(Call::Publish { publication }),
        Change::Join { acceptance } => Some(Call::Join { acceptance }),
        Change::Leave { organization } => Some(Call::Leave { organization }),
        Change::Offer {
            resource_org,
            subject,
            offer_revision,
        } if resource_org == *organization => Some(Call::Offer {
            subject,
            offer_revision,
        }),
        Change::WithdrawOffer {
            resource_org,
            subject,
            offer_revision,
        } if resource_org == *organization => Some(Call::WithdrawOffer {
            subject,
            offer_revision,
        }),
        _ => None,
    }
}

pub fn join_answer(enterprise: EnterpriseId, answer: Answer) -> JoinAnswer {
    match answer {
        Answer::Committed(revision) => JoinAnswer::Joined {
            enterprise,
            revision,
        },
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => JoinAnswer::Refused(refusal),
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(code = "unauthenticated", "enterprise join unauthenticated");
            JoinAnswer::Refused(Refusal::NotPermitted)
        }
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            ..
        } => JoinAnswer::Refused(Refusal::AcceptanceStale),
        Answer::Error {
            code: ErrorCode::Busy,
            ..
        } => JoinAnswer::Busy,
        Answer::Error { .. }
        | Answer::View(_)
        | Answer::NotModified
        | Answer::Invited { .. }
        | Answer::Unchanged
        | Answer::Bound { .. }
        | Answer::People(_) => JoinAnswer::Unreachable,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdminRelayAnswer {
    Committed(Revision),
    Invited {
        revision: Revision,
        invite: InviteRef,
        token: Box<InviteToken>,
    },
    Refused(Refusal),
    SessionInvalid,
    Conflict,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdminPeopleAnswer {
    Page(crate::application::calls::AdminPeoplePage),
    Refused(Refusal),
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdminCaller<'a> {
    Token(&'a str),
    Local(PersonId),
}

#[async_trait]
pub trait AuthorityAdmin: Send + Sync {
    async fn relay_admin(
        &self,
        enterprise: &EnterpriseId,
        caller: AdminCaller<'_>,
        expected: Revision,
        change: AdminChange,
    ) -> AdminRelayAnswer;

    async fn admin_people(
        &self,
        person: &PersonId,
        query: Option<&str>,
        after: Option<&PersonId>,
        standing: Option<crate::domain::Standing>,
    ) -> AdminPeopleAnswer;

    fn authority_origin(&self) -> Option<HttpOrigin>;
}

pub trait EnterpriseWireCodec: Send + Sync {
    fn decode_invite_token(&self, raw: &str) -> Option<InviteToken>;

    fn encode_invite_token(&self, token: &InviteToken) -> Option<String>;

    fn admin_intent_nonce(
        &self,
        enterprise: &EnterpriseId,
        audience: &HttpOrigin,
        change: &AdminChange,
        expected: Revision,
    ) -> String;
}

pub fn admin_relay_answer(answer: Answer, current_revision: Revision) -> AdminRelayAnswer {
    match answer {
        Answer::Committed(revision) => AdminRelayAnswer::Committed(revision),
        Answer::Unchanged => AdminRelayAnswer::Committed(current_revision),
        Answer::Invited {
            revision,
            invite,
            token,
        } => AdminRelayAnswer::Invited {
            revision,
            invite,
            token,
        },
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => AdminRelayAnswer::Refused(refusal),
        Answer::Error {
            code: ErrorCode::SessionInvalid,
            ..
        } => AdminRelayAnswer::SessionInvalid,
        Answer::Error {
            code: ErrorCode::Conflict,
            ..
        } => AdminRelayAnswer::Conflict,
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(
                code = "unauthenticated",
                "enterprise admin relay unauthenticated"
            );
            AdminRelayAnswer::Unavailable
        }
        Answer::Error { .. }
        | Answer::View(_)
        | Answer::NotModified
        | Answer::Bound { .. }
        | Answer::People(_) => AdminRelayAnswer::Unavailable,
    }
}

pub fn admin_people_answer(answer: Answer) -> AdminPeopleAnswer {
    match answer {
        Answer::People(page) => AdminPeopleAnswer::Page(page),
        Answer::Error {
            code: ErrorCode::Refused(refusal),
            ..
        } => AdminPeopleAnswer::Refused(refusal),
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            ..
        } => {
            tracing::warn!(
                code = "unauthenticated",
                "enterprise admin people unauthenticated"
            );
            AdminPeopleAnswer::Unavailable
        }
        Answer::Error { .. }
        | Answer::View(_)
        | Answer::NotModified
        | Answer::Committed(_)
        | Answer::Invited { .. }
        | Answer::Unchanged
        | Answer::Bound { .. } => AdminPeopleAnswer::Unavailable,
    }
}
