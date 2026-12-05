//! The organization registry's gateway registrations and share offers.
use super::ports::{AccessError, Decision, PortFuture};
use crate::domain::{pairing::DeviceKey, GroupId, OrganizationId, OwnerRef, PrincipalId};

/// The most live share offers an organization keeps.
pub const MAX_ORG_OFFERS: usize = 1024;
/// The most live share offers one person has made.
pub const MAX_OFFERS_PER_SENDER: usize = 128;
/// The most gateway registrations an organization keeps.
pub const MAX_ORG_REGISTRATIONS: usize = 512;
/// The longest offer title, in bytes.
pub const MAX_OFFER_TITLE: usize = 200;
/// The longest relay address an offer names, in bytes.
pub const MAX_OFFER_RELAY: usize = 255;
/// How long a gateway's possession proof stays usable after it was made.
pub const MAX_GATEWAY_PROOF_AGE_MS: u64 = 5 * 60 * 1000;
/// The most guest-session decisions an organization keeps as evidence.
pub const KEPT_GUEST_ADMISSIONS: usize = 1024;

/// A guest-session statement the organization sealed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedStatement {
    /// The sealed statement, as the guest presents it.
    pub statement: String,
    /// When the statement stops holding, in Unix milliseconds.
    pub until_ms: u64,
}

/// Seals the guest-session statement for an admission, inside the save that
/// keeps the admission as evidence.
pub trait GuestStatementSeal: Send + Sync {
    /// The sealed statement for `reaching`, or `None` when it cannot be made;
    /// nothing is kept then.
    fn seal(&self, reaching: &Reaching) -> Option<SealedStatement>;
}

/// A gateway registration O signed: who owns the gateway key, until when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayRegistration {
    /// The registered gateway's key.
    pub gateway_key: DeviceKey,
    /// The person it is registered to.
    pub owner: PrincipalId,
    /// When the gateway made the possession proof it was registered with.
    pub proved_at_ms: u64,
    /// When O signed it.
    pub issued_at_ms: u64,
    /// When it lapses.
    pub until_ms: u64,
}

/// A pointer to work shared from a registered gateway.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareOffer {
    /// The offer's id.
    pub id: String,
    /// The gateway that holds the shared work.
    pub gateway_key: DeviceKey,
    /// The relay the gateway serves through.
    pub relay: Option<String>,
    /// The person who posted it.
    pub from: PrincipalId,
    /// The person or team it reaches.
    pub subject: OwnerRef,
    /// What the sender called the work.
    pub title: Option<String>,
    /// When it was posted.
    pub offered_at_ms: u64,
}

/// What a person asks to post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferRequest {
    /// The sender's id for this request; a repeat answers the same offer.
    pub request_id: String,
    /// The gateway that holds the shared work.
    pub gateway_key: DeviceKey,
    /// The relay the gateway serves through.
    pub relay: Option<String>,
    /// The person or team it reaches.
    pub subject: OwnerRef,
    /// What the sender called the work.
    pub title: Option<String>,
}

/// One registry read for a person: their teams and the offers reaching them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaching {
    /// The registry revision it was read at.
    pub revision: u64,
    /// The person behind the caller.
    pub person: PrincipalId,
    /// Every team the person is in, ancestors included.
    pub groups: Vec<GroupId>,
    /// The live offers naming the person or one of those teams.
    pub offers: Vec<ShareOffer>,
}

/// A guest session O is asked to sign for the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestAdmission {
    /// The gateway the guest reads.
    pub gateway_key: DeviceKey,
    /// The reader's own key the statement names.
    pub guest_key: DeviceKey,
    /// When the statement lapses.
    pub until_ms: u64,
}

/// Why the registry refused an offer or registration change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferRefusal {
    /// A malformed request id, title or relay.
    Invalid,
    /// The caller has no active membership in the organization.
    NotAMember,
    /// The caller holds no live registration of that gateway.
    NotRegistered,
    /// The subject is no active person or live team of the organization.
    SubjectNotFound,
    /// No offer of the caller has that id.
    NotFound,
    /// No live offer from that gateway reaches the caller.
    NoOffer,
    /// The possession proof is too old, from the future, or no newer than
    /// the one the key is registered with.
    StaleProof,
    /// The organization or the sender keeps the most offers it may.
    Capacity,
    /// The registry could not be read or saved.
    Unavailable,
}

/// Which offer question is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferAction {
    /// Post an offer from a gateway.
    Offer,
    /// Withdraw an offer.
    Withdraw,
    /// Whether an offer reaches the person.
    Reach,
}

/// What is true when an offer question is asked.
#[derive(Clone, Copy, Debug)]
pub struct OfferPolicyFacts<'a> {
    /// The question.
    pub action: OfferAction,
    /// The person behind the caller.
    pub person: &'a PrincipalId,
    /// Every team the person is in, ancestors included.
    pub groups: &'a [GroupId],
    /// Who holds the live registration of the offer's gateway.
    pub registration_owner: Option<&'a PrincipalId>,
    /// Who posted the offer.
    pub offer_from: Option<&'a PrincipalId>,
    /// Who the offer names.
    pub subject: Option<&'a OwnerRef>,
}

/// Whether a person may post, withdraw or be reached by a share offer.
pub trait OfferPolicyEvaluator: Send + Sync {
    /// The policy's answer for `facts`.
    fn evaluate(&self, facts: &OfferPolicyFacts<'_>) -> Result<Decision, AccessError>;
}

/// The organization registry's gateway registrations and share offers.
pub trait OrgOffers: Send + Sync {
    /// Record `registration` as the latest of its gateway key, if the caller
    /// is an active member and its proof is fresh and newer than the proof
    /// the key is registered with; it replaces any earlier one.
    fn register<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        registration: GatewayRegistration,
        now_ms: u64,
    ) -> PortFuture<'a, (), OfferRefusal>;

    /// The person behind `caller`, when it holds an active membership.
    fn person<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
    ) -> PortFuture<'a, PrincipalId, OfferRefusal>;

    /// Keep `request` as an offer from the caller.
    fn offer<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        request: OfferRequest,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, String, OfferRefusal>;

    /// Remove the caller's offer `offer_id`.
    fn withdraw<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        offer_id: &'a str,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, (), OfferRefusal>;

    /// The caller's teams and the live offers reaching the caller.
    fn reaching<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Reaching, OfferRefusal>;

    /// Every offer the caller posted and has not withdrawn: the ones the
    /// policy lets the caller withdraw.
    fn sent<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Vec<ShareOffer>, OfferRefusal>;

    /// Decide whether an offer from `admission.gateway_key` reaches the
    /// caller and, in the same save, keep the decision as evidence, a
    /// refusal included. An issued decision is kept only with the statement
    /// `seal` made from the offers from that gateway; when it makes none,
    /// nothing is kept and the answer is `Unavailable`.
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
