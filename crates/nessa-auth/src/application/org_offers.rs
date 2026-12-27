use super::ports::{AccessError, Decision, PortFuture};
use crate::domain::{pairing::DeviceKey, GroupId, OrganizationId, OwnerRef, PrincipalId};

pub const MAX_ORG_OFFERS: usize = 1024;
pub const MAX_OFFERS_PER_SENDER: usize = 128;
pub const MAX_ORG_REGISTRATIONS: usize = 512;
pub const MAX_OFFER_TITLE: usize = 200;
pub const MAX_OFFER_RELAY: usize = 255;
pub const MAX_GATEWAY_PROOF_AGE_MS: u64 = 5 * 60 * 1000;
pub const KEPT_GUEST_ADMISSIONS: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedStatement {
    pub statement: String,
    pub until_ms: u64,
}

pub trait GuestStatementSeal: Send + Sync {
    fn seal(&self, reaching: &Reaching) -> Option<SealedStatement>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayRegistration {
    pub gateway_key: DeviceKey,
    pub owner: PrincipalId,
    pub proved_at_ms: u64,
    pub issued_at_ms: u64,
    pub until_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareOffer {
    pub id: String,
    pub gateway_key: DeviceKey,
    pub relay: Option<String>,
    pub from: PrincipalId,
    pub subject: OwnerRef,
    pub title: Option<String>,
    pub offered_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferRequest {
    pub request_id: String,
    pub gateway_key: DeviceKey,
    pub relay: Option<String>,
    pub subject: OwnerRef,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaching {
    pub revision: u64,
    pub person: PrincipalId,
    pub groups: Vec<GroupId>,
    pub offers: Vec<ShareOffer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestAdmission {
    pub gateway_key: DeviceKey,
    pub guest_key: DeviceKey,
    pub until_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferRefusal {
    Invalid,
    NotAMember,
    NotRegistered,
    SubjectNotFound,
    NotFound,
    NoOffer,
    StaleProof,
    Capacity,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferAction {
    Offer,
    Withdraw,
    Reach,
}

#[derive(Clone, Copy, Debug)]
pub struct OfferPolicyFacts<'a> {
    pub action: OfferAction,
    pub person: &'a PrincipalId,
    pub groups: &'a [GroupId],
    pub registration_owner: Option<&'a PrincipalId>,
    pub offer_from: Option<&'a PrincipalId>,
    pub subject: Option<&'a OwnerRef>,
}

pub trait OfferPolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: &OfferPolicyFacts<'_>) -> Result<Decision, AccessError>;
}

pub trait OrgOffers: Send + Sync {
    fn register<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        registration: GatewayRegistration,
        now_ms: u64,
    ) -> PortFuture<'a, (), OfferRefusal>;

    fn person<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
    ) -> PortFuture<'a, PrincipalId, OfferRefusal>;

    fn offer<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        request: OfferRequest,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, String, OfferRefusal>;

    fn withdraw<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        offer_id: &'a str,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, (), OfferRefusal>;

    fn reaching<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Reaching, OfferRefusal>;

    fn sent<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Vec<ShareOffer>, OfferRefusal>;

    fn admit_guest<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        admission: GuestAdmission,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
        seal: &'a dyn GuestStatementSeal,
    ) -> PortFuture<'a, SealedStatement, OfferRefusal>;
}
