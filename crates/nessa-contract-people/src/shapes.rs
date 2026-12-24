#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalMode, ConversationSummary, FollowId, FollowPlace, ProductGrant, WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseErrorCode {
    #[serde(rename = "enterprise_not_configured")]
    EnterpriseNotConfigured,
    #[serde(rename = "enterprise_unavailable")]
    EnterpriseUnavailable,
}
impl EnterpriseErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for EnterpriseErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseLeaveErrorCode {
    #[serde(rename = "enterprise_of_one")]
    EnterpriseOfOne,
    #[serde(rename = "enterprise_refused")]
    EnterpriseRefused,
    #[serde(rename = "enterprise_publication_too_large")]
    EnterprisePublicationTooLarge,
}
impl EnterpriseLeaveErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseOfOne => "enterprise_of_one",
            Self::EnterpriseRefused => "enterprise_refused",
            Self::EnterprisePublicationTooLarge => "enterprise_publication_too_large",
        }
    }
}
impl nessa_product_values::ErrorCode for EnterpriseLeaveErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseRole {
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "member")]
    Member,
}
impl EnterpriseRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseOrganization {
    pub organization_id: String,
    pub name: String,
    pub state: String,
    pub yours: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseViewAge {
    pub revision: u64,
    pub issued_at_ms: u64,
    pub age_ms: u64,
    pub max_age_ms: u64,
    pub fresh: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseStatusResult {
    pub enterprise_id: String,
    pub name: String,
    pub of_one: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub role: Option<EnterpriseRole>,
    pub organizations: Vec<EnterpriseOrganization>,
    pub complete: bool,
    pub view: EnterpriseViewAge,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrgDirectoryListing {
    #[serde(rename = "listed")]
    Listed,
    #[serde(rename = "hidden")]
    Hidden,
}
impl OrgDirectoryListing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Hidden => "hidden",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgRule {
    pub directory: OrgDirectoryListing,
    pub sharing_out: bool,
    pub sharing_in: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgPolicyGetResult {
    pub revision: u64,
    pub rule: OrgRule,
    pub chosen: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgPolicySetParams {
    pub revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub rule: Option<OrgRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgPolicySetResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrgPolicyErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "org_policy_unavailable")]
    OrgPolicyUnavailable,
    #[serde(rename = "org_policy_capacity")]
    OrgPolicyCapacity,
}
impl OrgPolicyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::OrgPolicyUnavailable => "org_policy_unavailable",
            Self::OrgPolicyCapacity => "org_policy_capacity",
        }
    }
}
impl nessa_product_values::ErrorCode for OrgPolicyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseLeaveResult {
    pub state: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseTokenParams {
    pub token: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseInspectInviteResult {
    pub enterprise: String,
    pub enterprise_name: String,
    pub organization_name: String,
    pub expires_at_ms: u64,
    pub authority_origin: String,
    pub fingerprint: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseJoinResult {
    pub state: String,
    pub enterprise: String,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRevisionResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseJoinErrorCode {
    #[serde(rename = "invite_token_invalid")]
    InviteTokenInvalid,
    #[serde(rename = "enterprise_refused")]
    EnterpriseRefused,
}
impl EnterpriseJoinErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InviteTokenInvalid => "invite_token_invalid",
            Self::EnterpriseRefused => "enterprise_refused",
        }
    }
}
impl nessa_product_values::ErrorCode for EnterpriseJoinErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseAdminErrorCode {
    #[serde(rename = "enterprise_refused")]
    EnterpriseRefused,
    #[serde(rename = "enterprise_sign_in_required")]
    EnterpriseSignInRequired,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
}
impl EnterpriseAdminErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseRefused => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
            Self::RevisionConflict => "revision_conflict",
        }
    }
}
impl nessa_product_values::ErrorCode for EnterpriseAdminErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRefusedDetails {
    pub refusal: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseInviteIssuer {
    pub person: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseOpenInvite {
    pub invite: String,
    pub organization_name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub issued_by: Option<EnterpriseInviteIssuer>,
    pub expires_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseInvitesResult {
    pub invites: Vec<EnterpriseOpenInvite>,
    pub complete: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseMembershipSource {
    #[serde(rename = "token_claim")]
    TokenClaim,
    #[serde(rename = "roster")]
    Roster,
    #[serde(rename = "feed")]
    Feed,
    #[serde(rename = "listing")]
    Listing,
}
impl EnterpriseMembershipSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TokenClaim => "token_claim",
            Self::Roster => "roster",
            Self::Feed => "feed",
            Self::Listing => "listing",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseIdentitySource {
    pub issuer: String,
    pub client: String,
    pub membership: EnterpriseMembershipSource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePrepareAdminPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<OrgRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<EnterpriseIdentitySource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admins: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePrepareAdminParams {
    pub method: String,
    pub params: EnterprisePrepareAdminPayload,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePrepareAdminResult {
    pub expected_revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub nonce: Option<String>,
    pub issuer: String,
    pub client_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseInviteParams {
    pub organization_name: String,
    pub expires_at_ms: u64,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseInviteResult {
    pub revision: u64,
    pub invite: String,
    pub token: String,
    pub fingerprint: String,
    pub expires_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseWithdrawInviteParams {
    pub invite: String,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRemoveOrgParams {
    pub organization: String,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseSetPolicyParams {
    pub policy: OrgRule,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseSetIdentityParams {
    pub identity: EnterpriseIdentitySource,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseAdminsSetParams {
    pub admins: Vec<String>,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePersonRenameParams {
    pub person: String,
    pub display_name: String,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePersonStandingParams {
    pub person: String,
    pub expected_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePeopleParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePeopleOrg {
    pub organization: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePeoplePerson {
    pub person: String,
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub email: Option<String>,
    pub standing: String,
    pub organizations: Vec<EnterprisePeopleOrg>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePeopleResult {
    pub people: Vec<EnterprisePeoplePerson>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedResourceRef {
    pub kind: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareSubjectRef {
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ShareAccessLevel {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "use")]
    Use,
}
impl ShareAccessLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "comment",
            Self::Use => "use",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareGrantParams {
    pub request_id: String,
    pub resource: SharedResourceRef,
    pub subject: ShareSubjectRef,
    pub access: ShareAccessLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareRevokeParams {
    pub request_id: String,
    pub resource: SharedResourceRef,
    pub subject: ShareSubjectRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareChangeResult {
    pub request_id: String,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareView {
    pub resource: SharedResourceRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<String>,
    pub subject: ShareSubjectRef,
    pub access: ShareAccessLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    pub shared_by: String,
    pub shared_at_ms: u64,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareListParams {
    pub resource: SharedResourceRef,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareListResult {
    pub shares: Vec<ShareView>,
    pub server_now_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareReceivedCursor {
    pub resource: SharedResourceRef,
    pub subject: ShareSubjectRef,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareReceivedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ShareReceivedCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareReceivedResult {
    pub shares: Vec<ShareView>,
    pub server_now_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ShareReceivedCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareChatsParams {
    pub channel_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareChatsResult {
    pub chats: Vec<ConversationSummary>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidatesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidatesResult {
    pub people: Vec<OwnerPerson>,
    pub teams: Vec<ShareCandidateTeam>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidateTeam {
    pub id: String,
    pub name: String,
    pub people: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ShareErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "share_not_found")]
    ShareNotFound,
    #[serde(rename = "share_subject_not_found")]
    ShareSubjectNotFound,
    #[serde(rename = "share_changed")]
    ShareChanged,
    #[serde(rename = "share_capacity")]
    ShareCapacity,
    #[serde(rename = "share_store_unavailable")]
    ShareStoreUnavailable,
}
impl ShareErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ShareNotFound => "share_not_found",
            Self::ShareSubjectNotFound => "share_subject_not_found",
            Self::ShareChanged => "share_changed",
            Self::ShareCapacity => "share_capacity",
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for ShareErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductPrincipal {
    pub id: String,
    pub kind: PrincipalKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
pub type PersonName = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductMembership {
    pub id: String,
    pub principal_id: String,
    pub organization_id: String,
    pub role: MembershipRole,
    pub state: MembershipState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductCredentialMetadata {
    pub id: String,
    pub principal_id: String,
    pub organization_id: String,
    pub audience_id: String,
    pub issued_at: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub revoked_at: Option<u64>,
    pub grants: Vec<ProductGrant>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialIssueParams {
    pub request_id: String,
    pub principal: ProductPrincipal,
    pub membership: ProductMembership,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    pub grants: Vec<ProductGrant>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialRevokeParams {
    pub request_id: String,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialIssueWindowParams {
    pub client: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuedCredentialResult {
    pub credential: ProductCredentialMetadata,
    pub secret: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExistingCredentialResult {
    pub credential: ProductCredentialMetadata,
    pub secret_unavailable: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialListResult {
    pub credentials: Vec<ProductCredentialMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outdated: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialRevokeResult {
    pub credential_id: String,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupListResult {
    pub revision: u64,
    pub groups: Vec<GroupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupView {
    pub id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub parent_id: Option<String>,
    pub name: String,
    pub member_count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMemberView {
    pub membership_id: String,
    pub principal_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMembersParams {
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMembersResult {
    pub revision: u64,
    pub group_id: String,
    pub members: Vec<GroupMemberView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupCreateParams {
    pub revision: u64,
    pub parent_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupRenameParams {
    pub revision: u64,
    pub group_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonRenameParams {
    pub revision: u64,
    pub principal_id: String,
    pub display_name: PersonName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonRenameResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MembershipSource {
    #[serde(rename = "feed")]
    Feed,
    #[serde(rename = "listing")]
    Listing,
    #[serde(rename = "roster")]
    Roster,
    #[serde(rename = "token")]
    Token,
}
impl MembershipSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Feed => "feed",
            Self::Listing => "listing",
            Self::Roster => "roster",
            Self::Token => "token",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonMembershipResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<MembershipSource>,
    pub managed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonInviteParams {
    pub email: String,
    pub role: MembershipRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonInviteResult {
    pub invite_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonWithdrawInviteParams {
    pub invite_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonRemoveParams {
    pub principal_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonRestoreParams {
    pub principal_id: String,
    pub role: MembershipRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonSetRoleParams {
    pub principal_id: String,
    pub role: MembershipRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonChangeResult {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonInvite {
    pub invite_id: String,
    pub email: String,
    pub role: MembershipRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invited_by: Option<String>,
    pub invited_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonInvitesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonInvitesResult {
    pub invites: Vec<PersonInvite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMoveParams {
    pub revision: u64,
    pub group_id: String,
    pub parent_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupDeleteParams {
    pub revision: u64,
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMemberParams {
    pub revision: u64,
    pub group_id: String,
    pub membership_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupChangeResult {
    pub revision: u64,
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GroupErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "group_not_found")]
    GroupNotFound,
    #[serde(rename = "group_parent_not_found")]
    GroupParentNotFound,
    #[serde(rename = "group_root_fixed")]
    GroupRootFixed,
    #[serde(rename = "group_cycle")]
    GroupCycle,
    #[serde(rename = "group_too_deep")]
    GroupTooDeep,
    #[serde(rename = "group_has_children")]
    GroupHasChildren,
    #[serde(rename = "group_owns_resources")]
    GroupOwnsResources,
    #[serde(rename = "group_has_shares")]
    GroupHasShares,
    #[serde(rename = "group_member_not_found")]
    GroupMemberNotFound,
    #[serde(rename = "group_already_member")]
    GroupAlreadyMember,
    #[serde(rename = "group_not_member")]
    GroupNotMember,
    #[serde(rename = "group_capacity")]
    GroupCapacity,
    #[serde(rename = "group_store_unavailable")]
    GroupStoreUnavailable,
}
impl GroupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::GroupNotFound => "group_not_found",
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupCycle => "group_cycle",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupHasChildren => "group_has_children",
            Self::GroupOwnsResources => "group_owns_resources",
            Self::GroupHasShares => "group_has_shares",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupAlreadyMember => "group_already_member",
            Self::GroupNotMember => "group_not_member",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for GroupErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PersonErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "person_not_found")]
    PersonNotFound,
    #[serde(rename = "person_capacity")]
    PersonCapacity,
    #[serde(rename = "person_store_unavailable")]
    PersonStoreUnavailable,
    #[serde(rename = "membership_managed_by_provider")]
    MembershipManagedByProvider,
    #[serde(rename = "invite_not_found")]
    InviteNotFound,
    #[serde(rename = "person_standing_conflict")]
    PersonStandingConflict,
    #[serde(rename = "person_last_admin")]
    PersonLastAdmin,
}
impl PersonErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::PersonNotFound => "person_not_found",
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::InviteNotFound => "invite_not_found",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}
impl nessa_product_values::ErrorCode for PersonErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PrincipalKind {
    #[serde(rename = "human")]
    Human,
    #[serde(rename = "integration")]
    Integration,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "gateway")]
    Gateway,
}
impl PrincipalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Integration => "integration",
            Self::Agent => "agent",
            Self::Gateway => "gateway",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MembershipRole {
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "member")]
    Member,
}
impl MembershipRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MembershipState {
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "disabled")]
    Disabled,
}
impl MembershipState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCapabilitiesRefusedDetails {
    pub policies: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCapability {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "drive")]
    Drive,
}
impl ConversationCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "comment",
            Self::Drive => "drive",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationToolPreset {
    #[serde(rename = "read_only_tools")]
    ReadOnlyTools,
    #[serde(rename = "no_shell")]
    NoShell,
    #[serde(rename = "ask_everything")]
    AskEverything,
    #[serde(rename = "all")]
    All,
}
impl ConversationToolPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnlyTools => "read_only_tools",
            Self::NoShell => "no_shell",
            Self::AskEverything => "ask_everything",
            Self::All => "all",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationToolPolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<ConversationToolPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deny: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationShareParams {
    pub conversation_id: String,
    pub request_id: String,
    pub credential_id: String,
    pub capabilities: Vec<ConversationCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ConversationToolPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_policy_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUnshareParams {
    pub conversation_id: String,
    pub request_id: String,
    pub credential_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_policy_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSharesCursor {
    pub granted_at_ms: u64,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSharesParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationSharesCursor>,
    pub page_size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationShare {
    pub credential_id: String,
    pub capabilities: Vec<ConversationCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ConversationToolPolicy>,
    pub policy_revision: u64,
    pub granted_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSharesResult {
    pub items: Vec<ConversationShare>,
    pub change_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationSharesCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationShareResult {
    pub request_id: String,
    pub applied: bool,
    pub policy_revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CredentialErrorCode {
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "browser_login_codes_full")]
    BrowserLoginCodesFull,
    #[serde(rename = "credential_capacity")]
    CredentialCapacity,
    #[serde(rename = "credential_conflict")]
    CredentialConflict,
    #[serde(rename = "credential_not_found")]
    CredentialNotFound,
    #[serde(rename = "credential_store_unavailable")]
    CredentialStoreUnavailable,
    #[serde(rename = "display_name_required")]
    DisplayNameRequired,
}
impl CredentialErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::BrowserLoginCodesFull => "browser_login_codes_full",
            Self::CredentialCapacity => "credential_capacity",
            Self::CredentialConflict => "credential_conflict",
            Self::CredentialNotFound => "credential_not_found",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
            Self::DisplayNameRequired => "display_name_required",
        }
    }
}
impl nessa_product_values::ErrorCode for CredentialErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserLoginCodeResult {
    pub code: String,
    pub credential_id: String,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsFollowParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantHeld {
    pub capabilities: String,
    pub policy_revision: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantFollowed {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<GrantHeld>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerTransferParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub to: WorkOwner,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerTransferResult {
    pub from: WorkOwner,
    pub to: WorkOwner,
    pub conversations: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerChoicesResult {
    pub revision: u64,
    pub owners: Vec<OwnerChoice>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerChoice {
    pub owner: WorkOwner,
    #[serde(deserialize_with = "Option::deserialize")]
    pub name: Option<String>,
    pub people: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerPeopleParams {
    pub owner: WorkOwner,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerPeopleResult {
    pub people: Vec<OwnerPerson>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerPerson {
    pub principal_id: String,
    pub you: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DirectoryCapability {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "write")]
    Write,
}
impl DirectoryCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryShareParams {
    pub request_id: String,
    pub credential_id: String,
    pub path: String,
    pub capabilities: Vec<DirectoryCapability>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryShareResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryRevokeParams {
    pub request_id: String,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryRevokeResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryGrant {
    pub receiver_id: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub capabilities: Vec<DirectoryCapability>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryGrantsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryGrantsResult {
    pub grants: Vec<DirectoryGrant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthorizeParameter {
    pub name: String,
    pub value: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentityProviderDiscovery {
    pub issuer: String,
    pub client_id: String,
    pub audience: String,
    pub scopes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorize_parameters: Option<Vec<AuthorizeParameter>>,
    pub presented_token: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgKeysResult {
    pub organization_id: String,
    pub organization_name: String,
    pub keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgAttestGatewayParams {
    pub gateway_key: String,
    pub proof: String,
    pub proved_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgStatementResult {
    pub statement: String,
    pub until_ms: u64,
    pub server_now_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgAttestSessionParams {
    pub gateway_key: String,
    pub guest_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OfferSubject {
    pub kind: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOfferParams {
    pub request_id: String,
    pub gateway_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    pub subject: OfferSubject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOfferResult {
    pub offer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOfferRevokeParams {
    pub offer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOffersParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOfferView {
    pub offer_id: String,
    pub gateway_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    pub from: String,
    pub subject: OfferSubject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub offered_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOffersResult {
    pub offers: Vec<ShareOfferView>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrgErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_a_member")]
    NotAMember,
    #[serde(rename = "gateway_proof_invalid")]
    GatewayProofInvalid,
    #[serde(rename = "no_offer")]
    NoOffer,
    #[serde(rename = "not_registered")]
    NotRegistered,
    #[serde(rename = "subject_not_found")]
    SubjectNotFound,
    #[serde(rename = "offer_not_found")]
    OfferNotFound,
    #[serde(rename = "offer_capacity")]
    OfferCapacity,
    #[serde(rename = "org_unavailable")]
    OrgUnavailable,
}
impl OrgErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAMember => "not_a_member",
            Self::GatewayProofInvalid => "gateway_proof_invalid",
            Self::NoOffer => "no_offer",
            Self::NotRegistered => "not_registered",
            Self::SubjectNotFound => "subject_not_found",
            Self::OfferNotFound => "offer_not_found",
            Self::OfferCapacity => "offer_capacity",
            Self::OrgUnavailable => "org_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for OrgErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgLinkParams {
    pub organization_id: String,
    pub organization_name: String,
    pub keys: Vec<String>,
    pub registration: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renews: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgLinkView {
    pub organization_id: String,
    pub organization_name: String,
    pub keys: Vec<String>,
    pub registered_until_ms: u64,
    pub renew_from_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgLinkStatusResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<OrgLinkView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_with: Option<Vec<OfferSubject>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_with_complete: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgUnlinkResult {
    pub removed_shares: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgGatewayProofParams {
    pub organization_id: String,
    pub person: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrgGatewayProofResult {
    pub gateway_key: String,
    pub proof: String,
    pub proved_at_ms: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrgLinkErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "org_mismatch")]
    OrgMismatch,
    #[serde(rename = "person_mismatch")]
    PersonMismatch,
    #[serde(rename = "org_link_unavailable")]
    OrgLinkUnavailable,
    #[serde(rename = "statement_malformed")]
    StatementMalformed,
    #[serde(rename = "statement_bad_signature")]
    StatementBadSignature,
    #[serde(rename = "statement_wrong_kind")]
    StatementWrongKind,
    #[serde(rename = "statement_unknown_signer")]
    StatementUnknownSigner,
    #[serde(rename = "statement_other_organization")]
    StatementOtherOrganization,
    #[serde(rename = "statement_other_gateway")]
    StatementOtherGateway,
    #[serde(rename = "statement_other_key")]
    StatementOtherKey,
    #[serde(rename = "statement_not_yet_valid")]
    StatementNotYetValid,
    #[serde(rename = "statement_expired")]
    StatementExpired,
    #[serde(rename = "statement_too_long")]
    StatementTooLong,
    #[serde(rename = "statement_older")]
    StatementOlder,
    #[serde(rename = "org_link_changed")]
    OrgLinkChanged,
}
impl OrgLinkErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::OrgMismatch => "org_mismatch",
            Self::PersonMismatch => "person_mismatch",
            Self::OrgLinkUnavailable => "org_link_unavailable",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementOlder => "statement_older",
            Self::OrgLinkChanged => "org_link_changed",
        }
    }
}
impl nessa_product_values::ErrorCode for OrgLinkErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestRefreshParams {
    pub statement: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestRefreshResult {
    pub until_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestKeyResult {
    pub guest_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorStatementParams {
    pub toward: String,
    pub window_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorStatementResult {
    pub statement: String,
    pub until_ms: u64,
    pub origin: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestDialParams {
    pub gateway_key: String,
    pub statement: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestDialResult {
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestHangUpParams {
    pub gateway_key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GuestDialErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "org_not_linked")]
    OrgNotLinked,
    #[serde(rename = "guest_capacity")]
    GuestCapacity,
    #[serde(rename = "guest_unavailable")]
    GuestUnavailable,
    #[serde(rename = "statement_malformed")]
    StatementMalformed,
    #[serde(rename = "statement_bad_signature")]
    StatementBadSignature,
    #[serde(rename = "statement_wrong_kind")]
    StatementWrongKind,
    #[serde(rename = "statement_unknown_signer")]
    StatementUnknownSigner,
    #[serde(rename = "statement_other_organization")]
    StatementOtherOrganization,
    #[serde(rename = "statement_other_gateway")]
    StatementOtherGateway,
    #[serde(rename = "statement_other_key")]
    StatementOtherKey,
    #[serde(rename = "statement_not_yet_valid")]
    StatementNotYetValid,
    #[serde(rename = "statement_expired")]
    StatementExpired,
    #[serde(rename = "statement_too_long")]
    StatementTooLong,
}
impl GuestDialErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::OrgNotLinked => "org_not_linked",
            Self::GuestCapacity => "guest_capacity",
            Self::GuestUnavailable => "guest_unavailable",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
        }
    }
}
impl nessa_product_values::ErrorCode for GuestDialErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GuestErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_a_guest")]
    NotAGuest,
    #[serde(rename = "guest_session_ended")]
    GuestSessionEnded,
    #[serde(rename = "statement_malformed")]
    StatementMalformed,
    #[serde(rename = "statement_bad_signature")]
    StatementBadSignature,
    #[serde(rename = "statement_wrong_kind")]
    StatementWrongKind,
    #[serde(rename = "statement_unknown_signer")]
    StatementUnknownSigner,
    #[serde(rename = "statement_other_organization")]
    StatementOtherOrganization,
    #[serde(rename = "statement_other_gateway")]
    StatementOtherGateway,
    #[serde(rename = "statement_other_key")]
    StatementOtherKey,
    #[serde(rename = "statement_not_yet_valid")]
    StatementNotYetValid,
    #[serde(rename = "statement_expired")]
    StatementExpired,
    #[serde(rename = "statement_too_long")]
    StatementTooLong,
    #[serde(rename = "statement_older")]
    StatementOlder,
}
impl GuestErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAGuest => "not_a_guest",
            Self::GuestSessionEnded => "guest_session_ended",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementOlder => "statement_older",
        }
    }
}
impl nessa_product_values::ErrorCode for GuestErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentProfile {
    pub profile_id: String,
    pub owner_id: String,
    pub name: String,
    pub agent: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
    pub connector_ids: Vec<String>,
    pub bound_conversations: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppReadParams {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppReadResult {
    pub registered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppRegisterParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_organization: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppRegisterResult {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorAuthorizeResult {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorChangeResult {
    pub request_id: String,
    pub applied: bool,
    pub revision: u64,
    pub connector_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorCreateParams {
    pub request_id: String,
    pub revision: u64,
    pub owner_id: String,
    pub kind: ConnectorKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation_id: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConnectorErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "connector_not_found")]
    ConnectorNotFound,
    #[serde(rename = "connector_owner_not_found")]
    ConnectorOwnerNotFound,
    #[serde(rename = "connector_in_use")]
    ConnectorInUse,
    #[serde(rename = "connector_url_invalid")]
    ConnectorUrlInvalid,
    #[serde(rename = "connector_registration_unsupported")]
    ConnectorRegistrationUnsupported,
    #[serde(rename = "connector_discovery_failed")]
    ConnectorDiscoveryFailed,
    #[serde(rename = "connector_capacity")]
    ConnectorCapacity,
    #[serde(rename = "connector_store_unavailable")]
    ConnectorStoreUnavailable,
    #[serde(rename = "connector_forbidden")]
    ConnectorForbidden,
    #[serde(rename = "github_app_not_registered")]
    GithubAppNotRegistered,
    #[serde(rename = "github_app_unavailable")]
    GithubAppUnavailable,
    #[serde(rename = "github_installation_unknown")]
    GithubInstallationUnknown,
}
impl ConnectorErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorOwnerNotFound => "connector_owner_not_found",
            Self::ConnectorInUse => "connector_in_use",
            Self::ConnectorUrlInvalid => "connector_url_invalid",
            Self::ConnectorRegistrationUnsupported => "connector_registration_unsupported",
            Self::ConnectorDiscoveryFailed => "connector_discovery_failed",
            Self::ConnectorCapacity => "connector_capacity",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
            Self::GithubAppNotRegistered => "github_app_not_registered",
            Self::GithubAppUnavailable => "github_app_unavailable",
            Self::GithubInstallationUnknown => "github_installation_unknown",
        }
    }
}
impl nessa_product_values::ErrorCode for ConnectorErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConnectorKind {
    #[serde(rename = "remote_mcp")]
    RemoteMcp,
    #[serde(rename = "github_app")]
    GithubApp,
}
impl ConnectorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemoteMcp => "remote_mcp",
            Self::GithubApp => "github_app",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorListResult {
    pub revision: u64,
    pub connectors: Vec<TeamConnector>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorRefParams {
    pub request_id: String,
    pub revision: u64,
    pub connector_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConnectorStatus {
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "needs_consent")]
    NeedsConsent,
    #[serde(rename = "consent_pending")]
    ConsentPending,
    #[serde(rename = "not_required")]
    NotRequired,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl ConnectorStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NeedsConsent => "needs_consent",
            Self::ConsentPending => "consent_pending",
            Self::NotRequired => "not_required",
            Self::Unavailable => "unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileChangeResult {
    pub request_id: String,
    pub applied: bool,
    pub revision: u64,
    pub profile_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileConnectorParams {
    pub request_id: String,
    pub revision: u64,
    pub profile_id: String,
    pub connector_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProfileErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "profile_not_found")]
    ProfileNotFound,
    #[serde(rename = "profile_owner_not_found")]
    ProfileOwnerNotFound,
    #[serde(rename = "profile_agent_unsupported")]
    ProfileAgentUnsupported,
    #[serde(rename = "profile_model_unknown")]
    ProfileModelUnknown,
    #[serde(rename = "connector_not_found")]
    ConnectorNotFound,
    #[serde(rename = "connector_not_attachable")]
    ConnectorNotAttachable,
    #[serde(rename = "profile_in_use")]
    ProfileInUse,
    #[serde(rename = "profile_capacity")]
    ProfileCapacity,
    #[serde(rename = "profile_store_unavailable")]
    ProfileStoreUnavailable,
    #[serde(rename = "profile_forbidden")]
    ProfileForbidden,
}
impl ProfileErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileOwnerNotFound => "profile_owner_not_found",
            Self::ProfileAgentUnsupported => "profile_agent_unsupported",
            Self::ProfileModelUnknown => "profile_model_unknown",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorNotAttachable => "connector_not_attachable",
            Self::ProfileInUse => "profile_in_use",
            Self::ProfileCapacity => "profile_capacity",
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
            Self::ProfileForbidden => "profile_forbidden",
        }
    }
}
impl nessa_product_values::ErrorCode for ProfileErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileListResult {
    pub revision: u64,
    pub profiles: Vec<AgentProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_profile_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileRemoveParams {
    pub request_id: String,
    pub revision: u64,
    pub profile_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileSaveParams {
    pub request_id: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    pub owner_id: String,
    pub name: String,
    pub agent: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamConnector {
    pub connector_id: String,
    pub owner_id: String,
    pub kind: ConnectorKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation_id: Option<u64>,
    pub status: ConnectorStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<u64>,
    pub attached_to: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DirectoryErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "enterprise_not_configured")]
    EnterpriseNotConfigured,
    #[serde(rename = "enterprise_unavailable")]
    EnterpriseUnavailable,
    #[serde(rename = "directory_view_too_old")]
    DirectoryViewTooOld,
    #[serde(rename = "directory_cursor_stale")]
    DirectoryCursorStale,
}
impl DirectoryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::DirectoryViewTooOld => "directory_view_too_old",
            Self::DirectoryCursorStale => "directory_cursor_stale",
        }
    }
}
impl nessa_product_values::ErrorCode for DirectoryErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VisitorStatementErrorCode {
    #[serde(rename = "not_active_member")]
    NotActiveMember,
    #[serde(rename = "not_person_session")]
    NotPersonSession,
    #[serde(rename = "sharing_in_off")]
    SharingInOff,
    #[serde(rename = "target_has_no_origin")]
    TargetHasNoOrigin,
    #[serde(rename = "target_not_joined")]
    TargetNotJoined,
    #[serde(rename = "view_too_old")]
    ViewTooOld,
}
impl VisitorStatementErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotActiveMember => "not_active_member",
            Self::NotPersonSession => "not_person_session",
            Self::SharingInOff => "sharing_in_off",
            Self::TargetHasNoOrigin => "target_has_no_origin",
            Self::TargetNotJoined => "target_not_joined",
            Self::ViewTooOld => "view_too_old",
        }
    }
}
impl nessa_product_values::ErrorCode for VisitorStatementErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DeviceGrantErrorCode {
    #[serde(rename = "capabilities_refused")]
    CapabilitiesRefused,
    #[serde(rename = "conversation_deleted")]
    ConversationDeleted,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "conversation_storage_unavailable")]
    ConversationStorageUnavailable,
    #[serde(rename = "conversations_not_configured")]
    ConversationsNotConfigured,
    #[serde(rename = "share_grant_changed")]
    ShareGrantChanged,
    #[serde(rename = "share_target_not_paired")]
    ShareTargetNotPaired,
}
impl DeviceGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ShareGrantChanged => "share_grant_changed",
            Self::ShareTargetNotPaired => "share_target_not_paired",
        }
    }
}
impl nessa_product_values::ErrorCode for DeviceGrantErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum FolderGrantErrorCode {
    #[serde(rename = "directory_unavailable")]
    DirectoryUnavailable,
    #[serde(rename = "not_a_file")]
    NotAFile,
    #[serde(rename = "not_found")]
    NotFound,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "share_target_not_paired")]
    ShareTargetNotPaired,
    #[serde(rename = "unsupported")]
    Unsupported,
}
impl FolderGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DirectoryUnavailable => "directory_unavailable",
            Self::NotAFile => "not_a_file",
            Self::NotFound => "not_found",
            Self::RequestConflict => "request_conflict",
            Self::ShareTargetNotPaired => "share_target_not_paired",
            Self::Unsupported => "unsupported",
        }
    }
}
impl nessa_product_values::ErrorCode for FolderGrantErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectorySearchParams {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryOrganization {
    pub organization: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryPerson {
    pub person: String,
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub email: Option<String>,
    pub standing: String,
    pub organizations: Vec<DirectoryOrganization>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectorySearchResult {
    pub people: Vec<DirectoryPerson>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryTeamsParams {
    pub organization: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryTeam {
    pub group: String,
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub members: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryTeamsResult {
    pub teams: Vec<DirectoryTeam>,
    pub complete: bool,
}
