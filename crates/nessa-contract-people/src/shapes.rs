#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalMode, FollowId, FollowPlace, ProductGrant, SessionSummary, WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnterpriseErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl EnterpriseErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::Unavailable => "unavailable",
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
pub struct EnterpriseGetResult {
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
pub enum OrganizationDirectoryListing {
    #[serde(rename = "listed")]
    Listed,
    #[serde(rename = "hidden")]
    Hidden,
}
impl OrganizationDirectoryListing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Hidden => "hidden",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationRule {
    pub directory: OrganizationDirectoryListing,
    pub sharing_out: bool,
    pub sharing_in: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationGetPolicyResult {
    pub revision: u64,
    pub rule: OrganizationRule,
    pub chosen: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationSetPolicyParams {
    pub if_revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub rule: Option<OrganizationRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationSetPolicyResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrganizationPolicyErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "organization_policy_limit_reached")]
    OrganizationPolicyLimitReached,
}
impl OrganizationPolicyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::Unavailable => "unavailable",
            Self::OrganizationPolicyLimitReached => "organization_policy_limit_reached",
        }
    }
}
impl nessa_product_values::ErrorCode for OrganizationPolicyErrorCode {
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
pub struct EnterpriseGetInviteResult {
    pub enterprise: String,
    pub enterprise_name: String,
    pub organization_name: String,
    pub expires_at_ms: u64,
    pub authority_origin: String,
    pub fingerprint: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseGetWaitingInviteResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub token: Option<String>,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
}
impl EnterpriseAdminErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseRefused => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
            Self::RevisionMoved => "revision_moved",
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
pub struct EnterpriseListInvitesResult {
    pub items: Vec<EnterpriseOpenInvite>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseListAdminsResult {
    pub items: Vec<EnterpriseAdminRow>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseAdminRow {
    pub person: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub name: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub organization: Option<DirectoryOrganization>,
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
    pub policy: Option<OrganizationRule>,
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
pub struct EnterprisePrepareChangeParams {
    pub method: String,
    pub params: EnterprisePrepareAdminPayload,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePrepareChangeResult {
    pub revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub nonce: Option<String>,
    pub issuer: String,
    pub client_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseCreateInviteParams {
    pub organization_name: String,
    pub expires_at_ms: u64,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseCreateInviteResult {
    pub revision: u64,
    pub invite: String,
    pub token: String,
    pub fingerprint: String,
    pub expires_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRevokeInviteParams {
    pub invite: String,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRemoveOrganizationParams {
    pub organization: String,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseSetPolicyParams {
    pub policy: OrganizationRule,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseSetIdentityParams {
    pub identity: EnterpriseIdentitySource,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseSetAdminsParams {
    pub admins: Vec<String>,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseRenamePersonParams {
    pub person: String,
    pub display_name: String,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterprisePersonStandingParams {
    pub person: String,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseListPeopleParams {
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
pub struct EnterpriseListPeopleResult {
    pub items: Vec<EnterprisePeoplePerson>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<String>,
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
pub struct SharesSetParams {
    pub request_id: String,
    pub resource: SharedResourceRef,
    pub subject: ShareSubjectRef,
    pub access: ShareAccessLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesRevokeParams {
    pub request_id: String,
    pub resource: SharedResourceRef,
    pub subject: ShareSubjectRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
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
pub struct SharesListParams {
    pub resource: SharedResourceRef,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesListResult {
    pub items: Vec<ShareView>,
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
pub struct SharesListReceivedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ShareReceivedCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesListReceivedResult {
    pub items: Vec<ShareView>,
    pub server_now_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ShareReceivedCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesListSessionsParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesListSessionsResult {
    pub items: Vec<SessionSummary>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesGetCandidatesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharesGetCandidatesResult {
    pub people: Vec<OwnerPerson>,
    pub teams: Vec<ShareCandidateTeam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<Vec<ShareCandidateOrganization>>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidateOrganization {
    pub organization: DirectoryOrganization,
    pub people: Vec<ShareCandidatePerson>,
    pub teams: Vec<ShareCandidateOutsideTeam>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidatePerson {
    pub id: String,
    pub name: PersonName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCandidateOutsideTeam {
    pub id: String,
    pub name: String,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "share_limit_reached")]
    ShareLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl ShareErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ShareNotFound => "share_not_found",
            Self::ShareSubjectNotFound => "share_subject_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::ShareLimitReached => "share_limit_reached",
            Self::Unavailable => "unavailable",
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
    pub issued_at_seconds: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at_seconds: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub revoked_at_seconds: Option<u64>,
    pub grants: Vec<ProductGrant>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsIssueParams {
    pub request_id: String,
    pub principal: ProductPrincipal,
    pub membership: ProductMembership,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_seconds: Option<u64>,
    pub grants: Vec<ProductGrant>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsRevokeParams {
    pub request_id: String,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsIssueForWindowParams {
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
pub struct CredentialsIssueResult {
    pub credential: ProductCredentialMetadata,
    pub secret_unavailable: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsListResult {
    pub items: Vec<ProductCredentialMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outdated: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialsRevokeResult {
    pub credential_id: String,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsListResult {
    pub revision: u64,
    pub items: Vec<GroupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupView {
    pub group_id: String,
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
    pub role: MembershipRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsListMembersParams {
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsListMembersResult {
    pub revision: u64,
    pub group_id: String,
    pub items: Vec<GroupMemberView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsCreateParams {
    pub if_revision: u64,
    pub parent_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsRenameParams {
    pub if_revision: u64,
    pub group_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeopleRenameParams {
    pub if_revision: u64,
    pub principal_id: String,
    pub display_name: PersonName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeopleRenameResult {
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
pub struct OrganizationGetMembershipSourceResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<MembershipSource>,
    pub managed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitesCreateParams {
    pub email: String,
    pub role: MembershipRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<PersonName>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitesCreateResult {
    pub invite_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitesRevokeParams {
    pub invite_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeopleRemoveParams {
    pub principal_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeopleRestoreParams {
    pub principal_id: String,
    pub role: MembershipRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeopleSetRoleParams {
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
    pub invited_at_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_seconds: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitesListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitesListResult {
    pub items: Vec<PersonInvite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsMoveParams {
    pub if_revision: u64,
    pub group_id: String,
    pub parent_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupsDeleteParams {
    pub if_revision: u64,
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMemberParams {
    pub if_revision: u64,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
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
    #[serde(rename = "group_member_exists")]
    GroupMemberExists,
    #[serde(rename = "group_not_member")]
    GroupNotMember,
    #[serde(rename = "group_limit_reached")]
    GroupLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl GroupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::GroupNotFound => "group_not_found",
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupCycle => "group_cycle",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupHasChildren => "group_has_children",
            Self::GroupOwnsResources => "group_owns_resources",
            Self::GroupHasShares => "group_has_shares",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupMemberExists => "group_member_exists",
            Self::GroupNotMember => "group_not_member",
            Self::GroupLimitReached => "group_limit_reached",
            Self::Unavailable => "unavailable",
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "person_not_found")]
    PersonNotFound,
    #[serde(rename = "person_limit_reached")]
    PersonLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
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
            Self::RevisionMoved => "revision_moved",
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
            Self::Unavailable => "unavailable",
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
pub struct SessionCapabilitiesRefusedDetails {
    pub policies: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionCapability {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "drive")]
    Drive,
}
impl SessionCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Comment => "comment",
            Self::Drive => "drive",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionToolPreset {
    #[serde(rename = "read_only_tools")]
    ReadOnlyTools,
    #[serde(rename = "no_shell")]
    NoShell,
    #[serde(rename = "ask_everything")]
    AskEverything,
    #[serde(rename = "all")]
    All,
}
impl SessionToolPreset {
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
pub struct SessionToolPolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<SessionToolPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deny: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsSetParams {
    pub session_id: String,
    pub request_id: String,
    pub credential_id: String,
    pub capabilities: Vec<SessionCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<SessionToolPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsRevokeParams {
    pub session_id: String,
    pub request_id: String,
    pub credential_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSharesCursor {
    pub granted_at_ms: u64,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsListParams {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<SessionSharesCursor>,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionShare {
    pub credential_id: String,
    pub capabilities: Vec<SessionCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<SessionToolPolicy>,
    pub revision: u64,
    pub granted_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsListResult {
    pub items: Vec<SessionShare>,
    pub change_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<SessionSharesCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsSetResult {
    pub request_id: String,
    pub applied: bool,
    pub revision: u64,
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
pub struct CredentialsCreateLoginCodeResult {
    pub code: String,
    pub credential_id: String,
    pub expires_at_seconds: u64,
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
    pub revision: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantFollowed {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<GrantHeld>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnersSetParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub to: WorkOwner,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnersSetResult {
    pub from: WorkOwner,
    pub to: WorkOwner,
    pub sessions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnersListResult {
    pub revision: u64,
    pub items: Vec<OwnerChoice>,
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
pub struct OwnersListPeopleParams {
    pub owner: WorkOwner,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnersListPeopleResult {
    pub items: Vec<OwnerPerson>,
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
pub struct FolderGrantsSetParams {
    pub request_id: String,
    pub credential_id: String,
    pub path: String,
    pub capabilities: Vec<DirectoryCapability>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderGrantsSetResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderGrantsRevokeParams {
    pub request_id: String,
    pub credential_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderGrantsRevokeResult {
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
pub struct FolderGrantsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderGrantsListResult {
    pub items: Vec<DirectoryGrant>,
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
pub struct OrganizationListKeysResult {
    pub organization_id: String,
    pub organization_name: String,
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationAttestGatewayParams {
    pub gateway_key: String,
    pub proof: String,
    pub proved_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationStatementResult {
    pub statement: String,
    pub until_ms: u64,
    pub server_now_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationAttestGuestParams {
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
pub struct ShareOffersCreateParams {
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
pub struct ShareOffersCreateResult {
    pub offer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOffersRevokeParams {
    pub offer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareOffersListParams {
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
pub struct ShareOffersListResult {
    pub items: Vec<ShareOfferView>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrganizationErrorCode {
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
    #[serde(rename = "offer_limit_reached")]
    OfferLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl OrganizationErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAMember => "not_a_member",
            Self::GatewayProofInvalid => "gateway_proof_invalid",
            Self::NoOffer => "no_offer",
            Self::NotRegistered => "not_registered",
            Self::SubjectNotFound => "subject_not_found",
            Self::OfferNotFound => "offer_not_found",
            Self::OfferLimitReached => "offer_limit_reached",
            Self::Unavailable => "unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for OrganizationErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationLinkParams {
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
pub struct OrganizationLinkView {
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
pub struct OrganizationLinkStatusResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<OrganizationLinkView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_with: Option<Vec<OfferSubject>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_with_complete: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationUnlinkResult {
    pub removed_shares: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationProveGatewayParams {
    pub organization_id: String,
    pub person: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationProveGatewayResult {
    pub gateway_key: String,
    pub proof: String,
    pub proved_at_ms: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OrganizationLinkErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "organization_mismatch")]
    OrganizationMismatch,
    #[serde(rename = "person_mismatch")]
    PersonMismatch,
    #[serde(rename = "unavailable")]
    Unavailable,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
}
impl OrganizationLinkErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::OrganizationMismatch => "organization_mismatch",
            Self::PersonMismatch => "person_mismatch",
            Self::Unavailable => "unavailable",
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
            Self::RevisionMoved => "revision_moved",
        }
    }
}
impl nessa_product_values::ErrorCode for OrganizationLinkErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsRefreshParams {
    pub statement: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsRefreshResult {
    pub until_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsGetKeyResult {
    pub guest_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorsAttestParams {
    pub toward: String,
    pub window_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorsAttestResult {
    pub statement: String,
    pub until_ms: u64,
    pub origin: String,
    pub server_now_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorsListOffersResult {
    pub items: Vec<VisitorOffer>,
    pub server_now_ms: u64,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitorOffer {
    pub organization: DirectoryOrganization,
    pub subject: ShareSubjectRef,
    pub offer_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsDialParams {
    pub gateway_key: String,
    pub statement: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsDialResult {
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuestsHangUpParams {
    pub gateway_key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GuestDialErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "organization_not_linked")]
    OrganizationNotLinked,
    #[serde(rename = "guest_limit_reached")]
    GuestLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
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
            Self::OrganizationNotLinked => "organization_not_linked",
            Self::GuestLimitReached => "guest_limit_reached",
            Self::Unavailable => "unavailable",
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
    #[serde(rename = "guest_ended")]
    GuestEnded,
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
            Self::GuestEnded => "guest_ended",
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
    pub bound_sessions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppGetParams {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAppGetResult {
    pub registered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_app_id: Option<u64>,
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
pub struct ConnectorsAuthorizeResult {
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
pub struct ConnectorsCreateParams {
    pub request_id: String,
    pub if_revision: u64,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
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
    #[serde(rename = "connector_limit_reached")]
    ConnectorLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_allowed")]
    NotAllowed,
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
            Self::RevisionMoved => "revision_moved",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorOwnerNotFound => "connector_owner_not_found",
            Self::ConnectorInUse => "connector_in_use",
            Self::ConnectorUrlInvalid => "connector_url_invalid",
            Self::ConnectorRegistrationUnsupported => "connector_registration_unsupported",
            Self::ConnectorDiscoveryFailed => "connector_discovery_failed",
            Self::ConnectorLimitReached => "connector_limit_reached",
            Self::Unavailable => "unavailable",
            Self::NotAllowed => "not_allowed",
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
pub struct ConnectorsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorsListResult {
    pub revision: u64,
    pub items: Vec<TeamConnector>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorRefParams {
    pub request_id: String,
    pub if_revision: u64,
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
    pub if_revision: u64,
    pub profile_id: String,
    pub connector_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProfileErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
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
    #[serde(rename = "profile_limit_reached")]
    ProfileLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_allowed")]
    NotAllowed,
}
impl ProfileErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileOwnerNotFound => "profile_owner_not_found",
            Self::ProfileAgentUnsupported => "profile_agent_unsupported",
            Self::ProfileModelUnknown => "profile_model_unknown",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorNotAttachable => "connector_not_attachable",
            Self::ProfileInUse => "profile_in_use",
            Self::ProfileLimitReached => "profile_limit_reached",
            Self::Unavailable => "unavailable",
            Self::NotAllowed => "not_allowed",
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
pub struct AgentProfilesListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamProfileModel {
    pub agent: String,
    pub model_id: String,
    pub display_name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentProfilesListResult {
    pub revision: u64,
    pub items: Vec<AgentProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<TeamProfileModel>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentProfilesDeleteParams {
    pub request_id: String,
    pub if_revision: u64,
    pub profile_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentProfilesSaveParams {
    pub request_id: String,
    pub if_revision: u64,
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
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "directory_view_too_old")]
    DirectoryViewTooOld,
    #[serde(rename = "page_expired")]
    PageExpired,
}
impl DirectoryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSupported => "not_supported",
            Self::Unavailable => "unavailable",
            Self::DirectoryViewTooOld => "directory_view_too_old",
            Self::PageExpired => "page_expired",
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
    #[serde(rename = "not_a_person")]
    NotAPerson,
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
            Self::NotAPerson => "not_a_person",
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
    #[serde(rename = "session_deleted")]
    SessionDeleted,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "device_not_paired")]
    DeviceNotPaired,
}
impl DeviceGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionDeleted => "session_deleted",
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::NotSupported => "not_supported",
            Self::RevisionMoved => "revision_moved",
            Self::DeviceNotPaired => "device_not_paired",
        }
    }
}
impl nessa_product_values::ErrorCode for DeviceGrantErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFolder {
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFolderList {
    pub items: Vec<LinkedFolder>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFoldersListParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFoldersAddParams {
    pub request_id: String,
    pub project_id: String,
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFoldersRemoveParams {
    pub request_id: String,
    pub project_id: String,
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderAsksAnswerParams {
    pub request_id: String,
    pub ask_id: String,
    pub allow: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LinkedFolderErrorCode {
    #[serde(rename = "folder_ask_gone")]
    FolderAskGone,
    #[serde(rename = "too_many_folders")]
    TooManyFolders,
    #[serde(rename = "not_a_folder")]
    NotAFolder,
    #[serde(rename = "path_not_found")]
    PathNotFound,
    #[serde(rename = "folder_not_supported")]
    FolderNotSupported,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl LinkedFolderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FolderAskGone => "folder_ask_gone",
            Self::TooManyFolders => "too_many_folders",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::FolderNotSupported => "folder_not_supported",
            Self::Unavailable => "unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for LinkedFolderErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum FolderGrantErrorCode {
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_a_folder")]
    NotAFolder,
    #[serde(rename = "path_not_found")]
    PathNotFound,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "device_not_paired")]
    DeviceNotPaired,
    #[serde(rename = "folder_not_supported")]
    FolderNotSupported,
}
impl FolderGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::RequestReused => "request_reused",
            Self::DeviceNotPaired => "device_not_paired",
            Self::FolderNotSupported => "folder_not_supported",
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
pub struct EnterpriseSearchPeopleParams {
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
pub struct EnterpriseSearchPeopleResult {
    pub items: Vec<DirectoryPerson>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterpriseListTeamsParams {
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
pub struct EnterpriseListTeamsResult {
    pub items: Vec<DirectoryTeam>,
    pub complete: bool,
}
