//! Generated from protocol/product/v1.json and manifest.json. Do not edit.
//! Bounds are validated at the transport boundary; these are payload types only.
//! Variant names are the schema's wire spellings, so a shared prefix is the wire's.
#![allow(dead_code, clippy::enum_variant_names)]
use std::time::Duration;

use super::methods;
use crate::product_contract::generated::SessionCloseReason;
use nessa_auth::application::dto::{
    CredentialGrantDto, CredentialMetadataDto, MembershipInputDto, PrincipalInputDto,
};
use nessa_auth::domain::pairing::{ConsentIntentId, DeviceKey, InvitationId};
use nessa_product_values::{Method, ProductLane, TimeLimit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionChallenge {
    pub min_version: u64,
    pub max_version: u64,
    pub nonce: String,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductClientMetadata {
    pub id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProductSurfaceKind {
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "cli")]
    Cli,
}
impl ProductSurfaceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Cli => "cli",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductSurface {
    pub kind: ProductSurfaceKind,
    pub instance: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAuthenticateParams {
    pub min_version: u64,
    pub max_version: u64,
    pub nonce: String,
    pub credential: String,
    pub client: ProductClientMetadata,
    pub surface: ProductSurface,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductSessionReady {
    pub version: u64,
    pub gateway_id: String,
    pub build_version: String,
    pub principal_id: String,
    pub organization_id: String,
    pub membership_id: String,
    pub credential_id: String,
    pub audience_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at: Option<u64>,
    pub complete: bool,
    pub grants: Vec<CredentialGrantDto>,
    pub methods: Vec<String>,
}
pub type PersonName = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialIssueParams {
    pub request_id: String,
    pub principal: PrincipalInputDto,
    pub membership: MembershipInputDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    pub grants: Vec<CredentialGrantDto>,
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
    pub credential: CredentialMetadataDto,
    pub secret: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExistingCredentialResult {
    pub credential: CredentialMetadataDto,
    pub secret_unavailable: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialListResult {
    pub credentials: Vec<CredentialMetadataDto>,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionTermination {
    pub code: SessionCloseReason,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageStatus {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "injected")]
    Injected,
    #[serde(rename = "unresolved")]
    Unresolved,
}
impl ConversationMessageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Injected => "injected",
            Self::Unresolved => "unresolved",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPendingMode {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "steering")]
    Steering,
}
impl ConversationPendingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Steering => "steering",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationDisposition {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "injected")]
    Injected,
    #[serde(rename = "settled")]
    Settled,
}
impl ConversationDisposition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Injected => "injected",
            Self::Settled => "settled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationLifecyclePhase {
    #[serde(rename = "absent")]
    Absent,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "attached")]
    Attached,
    #[serde(rename = "failed")]
    Failed,
}
impl ConversationLifecyclePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Starting => "starting",
            Self::Attached => "attached",
            Self::Failed => "failed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationStartupFailureCode {
    #[serde(rename = "audit")]
    Audit,
    #[serde(rename = "provider")]
    Provider,
    #[serde(rename = "storage")]
    Storage,
    #[serde(rename = "cleanup")]
    Cleanup,
    #[serde(rename = "agent_unavailable")]
    AgentUnavailable,
    #[serde(rename = "context_not_restored")]
    ContextNotRestored,
    #[serde(rename = "agent_exited")]
    AgentExited,
}
impl ConversationStartupFailureCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Audit => "audit",
            Self::Provider => "provider",
            Self::Storage => "storage",
            Self::Cleanup => "cleanup",
            Self::AgentUnavailable => "agent_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentExited => "agent_exited",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStartupFailure {
    pub code: ConversationStartupFailureCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<ConversationAgentExit>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentExit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAttachmentEvidenceFailure {
    pub code: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLifecycle {
    pub phase: ConversationLifecyclePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<ConversationStartupFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_failure: Option<ConversationAttachmentEvidenceFailure>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionDenialSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_offered_permission_reviews")]
    SupportedForOfferedPermissionReviews,
}
impl PermissionDenialSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForOfferedPermissionReviews => {
                "supported_for_offered_permission_reviews"
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHookSuppressionSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_user_configured_hooks")]
    SupportedForUserConfiguredHooks,
}
impl NativeHookSuppressionSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForUserConfiguredHooks => "supported_for_user_configured_hooks",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHooksChoice {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "on")]
    On,
}
impl NativeHooksChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHooksAgent {
    #[serde(rename = "claude")]
    Claude,
    #[serde(rename = "codex")]
    Codex,
}
impl NativeHooksAgent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CompactionReportingSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_with_invocation_correlation")]
    SupportedWithInvocationCorrelation,
}
impl CompactionReportingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedWithInvocationCorrelation => "supported_with_invocation_correlation",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelSwitchReportingSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_after_validated_switch")]
    SupportedAfterValidatedSwitch,
}
impl ModelSwitchReportingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedAfterValidatedSwitch => "supported_after_validated_switch",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionDeferralSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_nonterminal_outcome")]
    SupportedWithNonterminalOutcome,
}
impl PermissionDeferralSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::Unsupported => "unsupported",
            Self::SupportedWithNonterminalOutcome => "supported_with_nonterminal_outcome",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ElicitationForwardingSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_correlated_round_trip")]
    SupportedWithCorrelatedRoundTrip,
}
impl ElicitationForwardingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedWithCorrelatedRoundTrip => "supported_with_correlated_round_trip",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PreToolPolicySupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_at_permission_gate")]
    SupportedAtPermissionGate,
}
impl PreToolPolicySupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedAtPermissionGate => "supported_at_permission_gate",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PolicyEndTurnSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_current_invocation")]
    SupportedForCurrentInvocation,
}
impl PolicyEndTurnSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForCurrentInvocation => "supported_for_current_invocation",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PolicyCloseSessionSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_session")]
    SupportedForSession,
}
impl PolicyCloseSessionSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForSession => "supported_for_session",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IncomingElicitationSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_correlated_round_trip")]
    SupportedWithCorrelatedRoundTrip,
}
impl IncomingElicitationSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedWithCorrelatedRoundTrip => "supported_with_correlated_round_trip",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentFeatures {
    pub permission_denial: PermissionDenialSupport,
    pub native_hook_suppression: NativeHookSuppressionSupport,
    pub native_hooks: NativeHooksChoice,
    pub compaction_reporting: CompactionReportingSupport,
    pub model_switch_reporting: ModelSwitchReportingSupport,
    pub permission_deferral: PermissionDeferralSupport,
    pub elicitation_forwarding: ElicitationForwardingSupport,
    pub pre_tool_policy: PreToolPolicySupport,
    pub policy_end_turn: PolicyEndTurnSupport,
    pub policy_close_session: PolicyCloseSessionSupport,
    pub incoming_elicitation: IncomingElicitationSupport,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCapabilities {
    pub queue: bool,
    pub steer: bool,
    pub resume: bool,
    pub permissions: bool,
    pub image_input: bool,
    pub agent_features: ConversationAgentFeatures,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAttachment {
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadedFileAttachment {
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFile {
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentBeginParams {
    pub conversation_id: String,
    pub request_id: String,
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReadParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
    pub offset: u64,
    pub max_bytes: u64,
}
pub type ArtifactId = String;
pub type ArtifactVersion = u64;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactSourceKind {
    #[serde(rename = "lease")]
    Lease,
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "app")]
    App,
}
impl ArtifactSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lease => "lease",
            Self::Person => "person",
            Self::App => "app",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSource {
    pub kind: ArtifactSourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactActorKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "agent")]
    Agent,
}
impl ArtifactActorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactActor {
    pub kind: ArtifactActorKind,
    pub person: String,
    pub surface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactGetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactGetResult {
    pub artifact: ConversationArtifact,
    pub change: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactKind {
    #[serde(rename = "document")]
    Document,
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "dashboard")]
    Dashboard,
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "word")]
    Word,
    #[serde(rename = "spreadsheet")]
    Spreadsheet,
    #[serde(rename = "slides")]
    Slides,
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "image")]
    Image,
    #[serde(rename = "video")]
    Video,
    #[serde(rename = "audio")]
    Audio,
    #[serde(rename = "code")]
    Code,
    #[serde(rename = "data")]
    Data,
    #[serde(rename = "archive")]
    Archive,
    #[serde(rename = "other")]
    Other,
}
impl ArtifactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Page => "page",
            Self::Dashboard => "dashboard",
            Self::Text => "text",
            Self::Word => "word",
            Self::Spreadsheet => "spreadsheet",
            Self::Slides => "slides",
            Self::Pdf => "pdf",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Code => "code",
            Self::Data => "data",
            Self::Archive => "archive",
            Self::Other => "other",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactReach {
    #[serde(rename = "own")]
    Own,
    #[serde(rename = "group")]
    Group,
    #[serde(rename = "share")]
    Share,
}
impl ArtifactReach {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Group => "group",
            Self::Share => "share",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactLibrarySort {
    #[serde(rename = "newest")]
    Newest,
    #[serde(rename = "recent")]
    Recent,
}
impl ArtifactLibrarySort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Recent => "recent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryCursor {
    pub incarnation: String,
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryParams {
    pub sort: ArtifactLibrarySort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ArtifactLibraryCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<ArtifactFolderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<ArtifactReach>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ArtifactKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub mime_type: String,
    pub kind: ArtifactKind,
    pub size: u64,
    pub version: ArtifactVersion,
    pub digest: String,
    pub recorded_at: u64,
    pub publisher: ArtifactActorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    pub reach: ArtifactReach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ArtifactPlace>,
    pub change: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryResult {
    pub rows: Vec<ArtifactLibraryRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactLibraryCursor>,
    pub whole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<ArtifactKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactOpenedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactOpenedResult {
    pub marked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactVersionsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ArtifactVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactVersionsResult {
    pub artifact_id: ArtifactId,
    pub versions: Vec<ConversationArtifact>,
    pub more: bool,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactUpload {
    pub digest: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReviseParams {
    pub conversation_id: String,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub base_version: ArtifactVersion,
    pub upload: ArtifactUpload,
    pub replace: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactWriteResult {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSaveParams {
    pub project_id: String,
    pub request_id: String,
    pub name: String,
    pub media_type: String,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSaveResult {
    pub request_id: String,
    pub conversation_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactAnchor {
    pub quote: String,
    pub prefix: String,
    pub suffix: String,
}
pub type ArtifactCommentId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentReply {
    pub reply_id: ArtifactCommentId,
    pub author: ArtifactActor,
    pub text: String,
    pub created_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactComment {
    pub comment_id: ArtifactCommentId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ArtifactAnchor>,
    pub outdated: bool,
    pub author: ArtifactActor,
    pub text: String,
    pub created_at: u64,
    pub replies: Vec<ArtifactCommentReply>,
    pub reply_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ArtifactCommentCursor>,
    pub resolved: bool,
}
pub type ArtifactCommentCursor = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ArtifactCommentCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentsResult {
    pub artifact_id: ArtifactId,
    pub comments: Vec<ArtifactComment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactCommentCursor>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRepliesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub before: ArtifactCommentCursor,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRepliesResult {
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub replies: Vec<ArtifactCommentReply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ArtifactCommentCursor>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ArtifactAnchor>,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReplyParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactResolveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub resolved: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentResult {
    pub request_id: String,
    pub comment: ArtifactComment,
    pub change: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactChangeKind {
    #[serde(rename = "version")]
    Version,
    #[serde(rename = "comments")]
    Comments,
    #[serde(rename = "renamed")]
    Renamed,
    #[serde(rename = "moved")]
    Moved,
    #[serde(rename = "unpublished")]
    Unpublished,
}
impl ArtifactChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Version => "version",
            Self::Comments => "comments",
            Self::Renamed => "renamed",
            Self::Moved => "moved",
            Self::Unpublished => "unpublished",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChanged {
    pub conversation_id: String,
    pub artifact_id: ArtifactId,
    pub kind: ArtifactChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ArtifactVersion>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationArtifactReference {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<ArtifactCommentId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReadResult {
    pub offset: u64,
    pub data: String,
}
pub type ChangesVersion = String;
pub type ChangesPath = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ChangedStatus {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "modified")]
    Modified,
    #[serde(rename = "deleted")]
    Deleted,
    #[serde(rename = "renamed")]
    Renamed,
    #[serde(rename = "submodule")]
    Submodule,
}
impl ChangedStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
            Self::Submodule => "submodule",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ChangesErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "changes_unavailable")]
    ChangesUnavailable,
    #[serde(rename = "changes_git_unavailable")]
    ChangesGitUnavailable,
    #[serde(rename = "changes_git_failed")]
    ChangesGitFailed,
    #[serde(rename = "guide_stale")]
    GuideStale,
    #[serde(rename = "guide_unknown_path")]
    GuideUnknownPath,
    #[serde(rename = "guide_incomplete")]
    GuideIncomplete,
    #[serde(rename = "guide_parts_out_of_range")]
    GuidePartsOutOfRange,
    #[serde(rename = "guide_bad_range")]
    GuideBadRange,
    #[serde(rename = "guide_bad_sequence")]
    GuideBadSequence,
    #[serde(rename = "guide_too_large")]
    GuideTooLarge,
}
impl ChangesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ChangesUnavailable => "changes_unavailable",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
            Self::GuideStale => "guide_stale",
            Self::GuideUnknownPath => "guide_unknown_path",
            Self::GuideIncomplete => "guide_incomplete",
            Self::GuidePartsOutOfRange => "guide_parts_out_of_range",
            Self::GuideBadRange => "guide_bad_range",
            Self::GuideBadSequence => "guide_bad_sequence",
            Self::GuideTooLarge => "guide_too_large",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<ChangesReadPage>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadPage {
    pub version: ChangesVersion,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesRepository {
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub branch: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub base_ref: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub base_commit: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangedFile {
    pub path: ChangesPath,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_path: Option<String>,
    pub status: ChangedStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub new_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub large_stamp: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesTotals {
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<ChangesRepository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<ChangedFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totals: Option<ChangesTotals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesFileParams {
    pub conversation_id: String,
    pub version: ChangesVersion,
    pub path: ChangesPath,
    pub side: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub new_blob: Option<String>,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesFileResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileLines {
    pub start: u64,
    pub end: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileRef {
    pub path: ChangesPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<FileLines>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SequenceActor {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SequenceStep {
    pub from: String,
    pub to: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sequence {
    pub actors: Vec<SequenceActor>,
    pub steps: Vec<SequenceStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeFlow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Sequence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Sequence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeOverview {
    pub title: String,
    pub summary: String,
    pub points: Vec<String>,
    pub flow: ChangeFlow,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuidePart {
    pub title: String,
    pub body: String,
    pub files: Vec<FileRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmallerGroup {
    pub label: String,
    pub files: Vec<FileRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmallerRest {
    pub label: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmaller {
    pub summary: String,
    pub groups: Vec<ChangeSmallerGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<ChangeSmallerRest>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeGuide {
    pub overview: ChangeOverview,
    pub parts: Vec<GuidePart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smaller: Option<ChangeSmaller>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideReadParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<ChangeGuide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideSetParams {
    pub conversation_id: String,
    pub version: ChangesVersion,
    pub guide: ChangeGuide,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideSetResult {
    pub root: String,
    pub version: ChangesVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentBeginResult {
    pub request_id: String,
    pub state: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ticket: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at_ms: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub mime_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentWriteParams {
    pub ticket: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentWriteResult {
    pub received: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub mime_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUsageLimit {
    pub provider: String,
    pub recovery: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_resuming: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessage {
    pub execution_id: String,
    pub turn: u64,
    pub user_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retried: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_attempt: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_owed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_sent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub status: ConversationMessageStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authentication_required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_work_failed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<ConversationUsageLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<ConversationBudgetExhausted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_facts: Option<ConversationTurnFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_target: Option<String>,
    pub parts: Vec<ConversationPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<ConversationPartPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationAgentPlan>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPending {
    pub execution_id: String,
    pub text: String,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub mode: ConversationPendingMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentSource {
    pub conversation_id: String,
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageApp {
    pub execution_id: String,
    pub tool_id: String,
    pub server: String,
    pub tool: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionOption {
    pub id: String,
    pub label: String,
    pub effect: ConversationPermissionOptionEffect,
    pub remembers: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionOptionEffect {
    #[serde(rename = "allow")]
    Allow,
    #[serde(rename = "deny")]
    Deny,
}
impl ConversationPermissionOptionEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionDeadline {
    pub wait_ms: u64,
    pub due_at_ms: u64,
    pub effect: ConversationPermissionOptionEffect,
    pub reason: String,
    pub stops_turn: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPublishAsk {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub title: String,
    pub kind: PageKind,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<CloudPageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub taken_down: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermission {
    pub review: String,
    pub execution_id: String,
    pub permission_id: String,
    pub tool_id: String,
    pub title: String,
    pub options: Vec<ConversationPermissionOption>,
    pub tool_name: String,
    pub origin: ConversationPermissionOrigin,
    pub ask: ConversationPermissionAsk,
    pub arguments_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<ConversationPermissionDeadline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<ConversationBrowserAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<ConversationPublishAsk>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReviewEntry {
    pub review: String,
    pub origin: String,
    pub tool_name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionEntry {
    pub question: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationTool {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_task_id: Option<String>,
    pub execution_id: String,
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub details: String,
    pub input: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<ConversationMcpTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_hooks: Option<NativeHooksChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<ConversationToolChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<ConversationToolStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_cut: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationToolStep {
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationToolChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub after: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMcpTool {
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetup {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub steps: Vec<ConversationSetupStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetupStep {
    pub step: String,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationView {
    pub conversation_id: String,
    pub revision: String,
    pub server_now_ms: u64,
    pub messages: Vec<ConversationMessage>,
    pub pending: Vec<ConversationPending>,
    pub permissions: Vec<ConversationReviewEntry>,
    pub tools: Vec<ConversationTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationAgentPlan>,
    pub capabilities: ConversationCapabilities,
    pub lifecycle: ConversationLifecycle,
    pub truncated: bool,
    pub earlier: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_view_error: Option<String>,
    pub queue_complete: bool,
    pub transcript_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<ConversationRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Vec<ConversationSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<ConversationLease>,
    pub artifacts: Vec<ConversationArtifact>,
    pub artifacts_total: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts_unread: Option<bool>,
    pub notes: Vec<ConversationNote>,
    pub handoffs: Vec<ConversationHandoff>,
    pub unreadable: Vec<ConversationUnreadable>,
    pub unreadable_truncated: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    pub questions: Vec<ConversationQuestionEntry>,
    pub approval_mode: ApprovalMode,
    pub approval_modes: Vec<ApprovalModeChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode_change: Option<ApprovalModeChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_change: Option<ModelChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit_auto_continue: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_change_effect: Option<ModelChangeEffect>,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationSandbox>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationArtifact {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub source: ArtifactSource,
    pub actor: ArtifactActor,
    pub recorded_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<ArtifactCommentId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCreateParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCreateResult {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWhoamiParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionIdentity {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub root_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub approval_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_execution_id: Option<String>,
    pub subagents: Vec<SessionChild>,
    pub truncated: bool,
    pub ownership_known: bool,
    pub guidance: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionChild {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub open: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadTranscriptParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_tools: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSearchTranscriptParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    pub query: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadAttachmentParams {
    pub conversation_id: String,
    pub attachment_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachment {
    pub attachment_id: String,
    pub mime_type: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptTool {
    pub tool_id: String,
    pub title: String,
    pub status: String,
    pub input: String,
    pub details: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptTurn {
    pub turn: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub said: String,
    pub reply: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<TranscriptTool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<TranscriptAttachment>>,
    pub clipped: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptPage {
    pub conversation_id: String,
    pub root_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_conversation_id: Option<String>,
    pub omitted_turns: u64,
    pub turns: Vec<TranscriptTurn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachmentRange {
    pub attachment_id: String,
    pub mime_type: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPeekResult {
    pub conversation_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub execution_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPartPosition {
    pub part: u64,
    pub byte: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPoint {
    pub execution_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<ConversationPartPosition>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadEarlierParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<ConversationPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_turn: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_turn: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEarlier {
    pub conversation_id: String,
    pub messages: Vec<ConversationMessage>,
    pub tools: Vec<ConversationTool>,
    pub handoffs: Vec<ConversationHandoff>,
    pub more: bool,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAsk {
    pub ask_id: String,
    pub question: String,
    pub choices: Vec<OwnerAskChoice>,
    pub recommended: u64,
    pub reason: String,
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_pause_ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<OwnerAskAccess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<Vec<OwnerAskAssumption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screening_deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_you: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskRuleRef {
    pub id: String,
    pub rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskAssumption {
    pub text: String,
    pub basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<OwnerAskRuleRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskAccess {
    pub mode: String,
    pub grants: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskChoice {
    pub label: String,
    pub consequence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pros: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cons: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecision {
    pub ask: OwnerAsk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OwnerDecisionOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_show_anyway: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OwnerDecisionState {
    #[serde(rename = "decided")]
    Decided,
    #[serde(rename = "returned")]
    Returned,
    #[serde(rename = "replaced")]
    Replaced,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
impl OwnerDecisionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decided => "decided",
            Self::Returned => "returned",
            Self::Replaced => "replaced",
            Self::Withdrawn => "withdrawn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecisionOutcome {
    pub state: OwnerDecisionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<String>,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionExplainParams {
    pub ask_id: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionExplainResult {
    pub ask_id: String,
    pub reason: String,
    pub explained_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionChangeNote {
    pub text: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogRow {
    pub ask_id: String,
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub ask: OwnerAsk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OwnerDecisionOutcome>,
    pub against_recommendation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_reason: Option<String>,
    pub changes: Vec<DecisionChangeNote>,
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogResult {
    pub rows: Vec<DecisionLogRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewTotals {
    pub decided: u64,
    pub by_you: u64,
    pub by_helper: u64,
    pub against: u64,
    pub sent_back: u64,
    pub guessed: u64,
    pub predicted: u64,
    pub rules: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionDayBucket {
    pub day_ms: u64,
    pub by_you: u64,
    pub by_helper: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionProjectSummary {
    pub project_id: String,
    pub name: String,
    pub totals: DecisionOverviewTotals,
    pub vision: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DecisionRecentActor {
    #[serde(rename = "you")]
    You,
    #[serde(rename = "helper")]
    Helper,
    #[serde(rename = "sent-back")]
    SentBack,
}
impl DecisionRecentActor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Helper => "helper",
            Self::SentBack => "sent-back",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionRecentRow {
    pub ask_id: String,
    pub question: String,
    pub answer: String,
    pub by: DecisionRecentActor,
    pub against: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taught: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub can_show_anyway: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub days: Vec<DecisionDayBucket>,
    pub totals: DecisionOverviewTotals,
    pub projects: Vec<DecisionProjectSummary>,
    pub recent: Vec<DecisionRecentRow>,
    pub proposals: Vec<ProjectRuleProposal>,
    pub guesses: Vec<DecisionAgentGuess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_question: Option<DecisionRuleQuestion>,
    pub helper: DecisionHelperSettingsState,
    pub notes: Vec<DecisionHelperNote>,
    pub truncated: bool,
    pub notes_truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleSource {
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumption: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleHistoryEntry {
    pub rev: u64,
    pub action: String,
    pub actor: String,
    pub at_ms: u64,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleRecord {
    pub id: String,
    pub project_id: String,
    pub text: String,
    pub state: String,
    pub rev: u64,
    pub source: ProjectRuleSource,
    pub updated_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<ProjectRuleHistoryEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleProposal {
    pub id: String,
    pub project_id: String,
    pub text: String,
    pub proposer: String,
    pub source: ProjectRuleSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub base_rev: u64,
    pub stale: bool,
    pub created_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRulesParams {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_history: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_inactive: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRulesResult {
    pub project_id: String,
    pub rules: Vec<ProjectRuleRecord>,
    pub proposals: Vec<ProjectRuleProposal>,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RuleChangeAction {
    #[serde(rename = "propose")]
    Propose,
    #[serde(rename = "confirm")]
    Confirm,
    #[serde(rename = "reject")]
    Reject,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "retire")]
    Retire,
    #[serde(rename = "decline")]
    Decline,
    #[serde(rename = "ask_question")]
    AskQuestion,
}
impl RuleChangeAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Propose => "propose",
            Self::Confirm => "confirm",
            Self::Reject => "reject",
            Self::Edit => "edit",
            Self::Retire => "retire",
            Self::Decline => "decline",
            Self::AskQuestion => "ask_question",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChangeParams {
    pub project_id: String,
    pub action: RuleChangeAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_rev: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ProjectRuleSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChangeResult {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<ProjectRuleRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<ProjectRuleProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperFlags {
    pub screen: bool,
    pub send_back: bool,
    pub easy_choices: String,
    pub easy_after_seconds: u64,
    pub ask_why: bool,
    pub rule_questions: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperSettingsState {
    pub defaults: DecisionHelperFlags,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<DecisionHelperFlags>,
    pub rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperChange {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easy_choices: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easy_after_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionSetHelperParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub change: DecisionHelperChange,
    pub base_rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperSettingsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionSetHelperResult {
    pub helper: DecisionHelperSettingsState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperNote {
    pub id: String,
    pub text: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_rev: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperReturn {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
    pub why: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperAnswered {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
    pub choice: String,
    pub reason: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperQueueParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperQueueResult {
    pub screening: u64,
    pub returned: Vec<DecisionHelperReturn>,
    pub answered: Vec<DecisionHelperAnswered>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionShowAnywayParams {
    pub conversation_id: String,
    pub ask_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionShowAnywayResult {
    pub ask: OwnerAsk,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionForgetNoteParams {
    pub note_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionForgetNoteResult {
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionAgentGuess {
    pub text: String,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionRuleQuestion {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChanged {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPlanProgress {
    pub completed: u64,
    pub in_progress: u64,
    pub total: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSummary {
    pub conversation_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub preview: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationPlanProgress>,
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<OwnerAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<ConversationQuestionEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListResult {
    pub conversations: Vec<ConversationSummary>,
    pub complete: bool,
    pub server_now_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_conversation_ids: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveCursor {
    pub incarnation: String,
    pub boundary: String,
    pub creation: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationObserveCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveResult {
    pub conversations: Vec<ConversationSummary>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationObserveCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSendParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub text: String,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_ask: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_selection: Option<ConversationExpectedSelection>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRemoveParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStopParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandOperation {
    #[serde(rename = "create")]
    Create,
    #[serde(rename = "submit")]
    Submit,
    #[serde(rename = "steer")]
    Steer,
    #[serde(rename = "stop")]
    Stop,
}
impl ConversationCommandOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Submit => "submit",
            Self::Steer => "steer",
            Self::Stop => "stop",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandStage {
    #[serde(rename = "accepted")]
    Accepted,
    #[serde(rename = "attempted")]
    Attempted,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "settled")]
    Settled,
}
impl ConversationCommandStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Attempted => "attempted",
            Self::Ready => "ready",
            Self::Settled => "settled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandOutcome {
    #[serde(rename = "dispatched")]
    Dispatched,
    #[serde(rename = "withdrawn")]
    Withdrawn,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "already_final")]
    AlreadyFinal,
    #[serde(rename = "no_effect")]
    NoEffect,
    #[serde(rename = "refused_after_save")]
    RefusedAfterSave,
    #[serde(rename = "unavailable_after_save")]
    UnavailableAfterSave,
}
impl ConversationCommandOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dispatched => "dispatched",
            Self::Withdrawn => "withdrawn",
            Self::Cancelled => "cancelled",
            Self::AlreadyFinal => "already_final",
            Self::NoEffect => "no_effect",
            Self::RefusedAfterSave => "refused_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCommandReceipt {
    pub request_id: String,
    pub stage: ConversationCommandStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ConversationCommandOutcome>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceiptParams {
    pub conversation_id: String,
    pub request_id: String,
    pub operation: ConversationCommandOperation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_ask: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<ImageAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<LinkedFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceiptResult {
    pub found: bool,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<ConversationCommandStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ConversationCommandOutcome>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSelectionErrorDetails {
    pub selection_outcome: ConversationSelectionOutcome,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationSelectionOutcome {
    #[serde(rename = "notApplied")]
    NotApplied,
}
impl ConversationSelectionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotApplied => "notApplied",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionSelectionState {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "consumed")]
    Consumed,
    #[serde(rename = "unknown")]
    Unknown,
}
impl ConversationPermissionSelectionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Consumed => "consumed",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionAnswerErrorDetails {
    pub selection_state: ConversationPermissionSelectionState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub review: String,
    pub permission_id: String,
    pub option_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionReviewParams {
    pub conversation_id: String,
    pub review: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionReviewParams {
    pub conversation_id: String,
    pub question: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionReviewResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionReviewResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCancelParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub review: String,
    pub permission_id: String,
    pub reason: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCloseParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationArchiveParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRenameParams {
    pub conversation_id: String,
    pub request_id: String,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDecisionsParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPauseAutoPickParams {
    pub conversation_id: String,
    pub ask_id: String,
    pub paused: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPauseAutoPickResult {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDecisionsResult {
    pub decisions: Vec<OwnerDecision>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDeleteParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete_artifacts: Option<bool>,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceipt {
    pub execution_id: String,
    pub disposition: ConversationDisposition,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMutationResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReorderParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_ids: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationReorderOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "queue_changed")]
    QueueChanged,
    #[serde(rename = "priority_conflict")]
    PriorityConflict,
}
impl ConversationReorderOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::QueueChanged => "queue_changed",
            Self::PriorityConflict => "priority_conflict",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReorderResult {
    pub request_id: String,
    pub outcome: ConversationReorderOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLease {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    pub dropped_events: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commands: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRuntime {
    pub model: String,
    pub provider: String,
    pub workspace: String,
    pub agent: String,
    pub model_name: String,
    pub context_window_tokens: u64,
    pub reasoning: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationNoticeKind {
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "hook")]
    Hook,
    #[serde(rename = "deadline")]
    Deadline,
}
impl ConversationNoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Hook => "hook",
            Self::Deadline => "deadline",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPart {
    pub offset: u64,
    pub kind: String,
    pub text: String,
    pub tool_id: String,
    pub notice_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice_kind: Option<ConversationNoticeKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionAsk {
    #[serde(rename = "tool")]
    Tool,
    #[serde(rename = "message")]
    Message,
}
impl ConversationPermissionAsk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Message => "message",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserAsk {
    pub tool: ConversationBrowserTool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sites: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<ConversationBrowserStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<ConversationBrowserTab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs_omitted: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserTab {
    pub title: String,
    pub site: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationBrowserTool {
    #[serde(rename = "browser_tabs")]
    BrowserTabs,
    #[serde(rename = "browser_read")]
    BrowserRead,
    #[serde(rename = "browser_screenshot")]
    BrowserScreenshot,
    #[serde(rename = "browser_navigate")]
    BrowserNavigate,
    #[serde(rename = "browser_act")]
    BrowserAct,
}
impl ConversationBrowserTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BrowserTabs => "browser_tabs",
            Self::BrowserRead => "browser_read",
            Self::BrowserScreenshot => "browser_screenshot",
            Self::BrowserNavigate => "browser_navigate",
            Self::BrowserAct => "browser_act",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserStep {
    pub kind: ConversationBrowserStepKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<i64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationBrowserStepKind {
    #[serde(rename = "click")]
    Click,
    #[serde(rename = "type")]
    Type,
    #[serde(rename = "press")]
    Press,
    #[serde(rename = "scroll")]
    Scroll,
    #[serde(rename = "select")]
    Select,
    #[serde(rename = "waitForLoad")]
    WaitForLoad,
}
impl ConversationBrowserStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Type => "type",
            Self::Press => "press",
            Self::Scroll => "scroll",
            Self::Select => "select",
            Self::WaitForLoad => "waitForLoad",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionOriginKind {
    #[serde(rename = "harness")]
    Harness,
    #[serde(rename = "app")]
    App,
}
impl ConversationPermissionOriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Harness => "harness",
            Self::App => "app",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionOrigin {
    pub kind: ConversationPermissionOriginKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppReference {
    pub execution_id: String,
    pub tool_id: String,
    pub instance_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReleaseAppParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpSendMessageParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpSendMessageResult {
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUpdateModelContextParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpCallToolParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpCallToolResult {
    pub result_json: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReadResourceParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    pub uri: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUiCsp {
    pub connect_domains: Vec<String>,
    pub resource_domains: Vec<String>,
    pub frame_domains: Vec<String>,
    pub base_uri_domains: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUiPermissions {
    pub camera: bool,
    pub microphone: bool,
    pub geolocation: bool,
    pub clipboard_write: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReadResourceResult {
    pub uri: String,
    pub mime_type: String,
    pub size: u64,
    pub sha256: String,
    pub ticket: String,
    pub expires_in_ms: u64,
    pub csp: McpUiCsp,
    pub permissions: McpUiPermissions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_border: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpRemoteErrorDetails {
    pub code: i64,
    pub message: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServerKind {
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "remote")]
    Remote,
}
impl McpServerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Remote => "remote",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerListEntry {
    pub kind: McpServerKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_names: Option<Vec<String>>,
    pub enabled: bool,
    pub managed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<McpServerAuthorization>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpAuthorizationPhase {
    #[serde(rename = "unauthenticated")]
    Unauthenticated,
    #[serde(rename = "consent_needed")]
    ConsentNeeded,
    #[serde(rename = "pending_consent")]
    PendingConsent,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "scope_required")]
    ScopeRequired,
    #[serde(rename = "authorization_incomplete")]
    AuthorizationIncomplete,
    #[serde(rename = "revoking")]
    Revoking,
    #[serde(rename = "revocation_incomplete")]
    RevocationIncomplete,
}
impl McpAuthorizationPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::ConsentNeeded => "consent_needed",
            Self::PendingConsent => "pending_consent",
            Self::Ready => "ready",
            Self::ScopeRequired => "scope_required",
            Self::AuthorizationIncomplete => "authorization_incomplete",
            Self::Revoking => "revoking",
            Self::RevocationIncomplete => "revocation_incomplete",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpRemoteObservation {
    #[serde(rename = "acknowledged")]
    Acknowledged,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "unconfirmed")]
    Unconfirmed,
}
impl McpRemoteObservation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Acknowledged => "acknowledged",
            Self::Unsupported => "unsupported",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerAuthorization {
    pub phase: McpAuthorizationPhase,
    pub generation: u64,
    pub token_expired: bool,
    pub refresh_failing: bool,
    pub scope_required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_observation: Option<McpRemoteObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domains_digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizeParams {
    pub revision: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizeResult {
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
pub struct AppsTrustedResult {
    pub servers: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUntrustParams {
    pub request_id: String,
    pub server: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUntrustResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppPackageAsset {
    pub path: String,
    pub bytes: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppPackage {
    pub manifest: String,
    pub assets: Vec<AppPackageAsset>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppViewPlace {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "pane")]
    Pane,
}
impl AppViewPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Pane => "pane",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppViewOpens {
    #[serde(rename = "here")]
    Here,
    #[serde(rename = "beside")]
    Beside,
}
impl AppViewOpens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppView {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub places: Vec<AppViewPlace>,
    pub opens: AppViewOpens,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppCommand {
    pub id: String,
    pub title: String,
    pub on: Vec<ReferenceKind>,
    pub view: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppReview {
    pub app_id: String,
    pub package_version: String,
    pub entrypoint: String,
    pub asset_count: u64,
    pub digest: String,
    pub requested_capabilities: Vec<AppRight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<AppServer>,
    pub desktop: Vec<AppDesktopRequest>,
    pub trust: AppTrust,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<AppSource>,
    pub views: Vec<AppView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppServer {
    pub entry: String,
    pub runtime: AppServerRuntime,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
    #[serde(rename = "local")]
    Local,
    #[serde(rename = "blocked")]
    Blocked,
}
impl AppTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
            Self::Local => "local",
            Self::Blocked => "blocked",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppDesktopRequest {
    #[serde(rename = "localCode")]
    LocalCode,
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "tray")]
    Tray,
}
impl AppDesktopRequest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCode => "localCode",
            Self::Notifications => "notifications",
            Self::Tray => "tray",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppServerRuntime {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "bun")]
    Bun,
}
impl AppServerRuntime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppRight {
    #[serde(rename = "chats.read")]
    ChatsRead,
    #[serde(rename = "chats.change")]
    ChatsChange,
    #[serde(rename = "chats.read.everywhere")]
    ChatsReadEverywhere,
    #[serde(rename = "chats.change.everywhere")]
    ChatsChangeEverywhere,
    #[serde(rename = "issues.read")]
    IssuesRead,
    #[serde(rename = "issues.change")]
    IssuesChange,
    #[serde(rename = "issues.read.everywhere")]
    IssuesReadEverywhere,
    #[serde(rename = "issues.change.everywhere")]
    IssuesChangeEverywhere,
    #[serde(rename = "artifacts.read")]
    ArtifactsRead,
    #[serde(rename = "artifacts.change")]
    ArtifactsChange,
    #[serde(rename = "artifacts.read.everywhere")]
    ArtifactsReadEverywhere,
    #[serde(rename = "artifacts.change.everywhere")]
    ArtifactsChangeEverywhere,
    #[serde(rename = "records.read")]
    RecordsRead,
    #[serde(rename = "records.change")]
    RecordsChange,
    #[serde(rename = "workspace.change")]
    WorkspaceChange,
    #[serde(rename = "workspace.read.everywhere")]
    WorkspaceReadEverywhere,
    #[serde(rename = "workspace.change.everywhere")]
    WorkspaceChangeEverywhere,
    #[serde(rename = "devices.read.everywhere")]
    DevicesReadEverywhere,
    #[serde(rename = "devices.change.everywhere")]
    DevicesChangeEverywhere,
    #[serde(rename = "terminals.read.everywhere")]
    TerminalsReadEverywhere,
    #[serde(rename = "terminals.change.everywhere")]
    TerminalsChangeEverywhere,
    #[serde(rename = "sharing.read")]
    SharingRead,
    #[serde(rename = "sharing.change")]
    SharingChange,
    #[serde(rename = "sharing.read.everywhere")]
    SharingReadEverywhere,
    #[serde(rename = "sharing.change.everywhere")]
    SharingChangeEverywhere,
    #[serde(rename = "voice.read.everywhere")]
    VoiceReadEverywhere,
    #[serde(rename = "voice.change.everywhere")]
    VoiceChangeEverywhere,
    #[serde(rename = "usage.read.everywhere")]
    UsageReadEverywhere,
    #[serde(rename = "usage.change.everywhere")]
    UsageChangeEverywhere,
    #[serde(rename = "agents.read")]
    AgentsRead,
    #[serde(rename = "agents.change.everywhere")]
    AgentsChangeEverywhere,
    #[serde(rename = "projects.read")]
    ProjectsRead,
    #[serde(rename = "projects.change")]
    ProjectsChange,
    #[serde(rename = "projects.read.everywhere")]
    ProjectsReadEverywhere,
    #[serde(rename = "projects.change.everywhere")]
    ProjectsChangeEverywhere,
    #[serde(rename = "compute.read.everywhere")]
    ComputeReadEverywhere,
    #[serde(rename = "compute.change.everywhere")]
    ComputeChangeEverywhere,
    #[serde(rename = "everything")]
    Everything,
}
impl AppRight {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChatsRead => "chats.read",
            Self::ChatsChange => "chats.change",
            Self::ChatsReadEverywhere => "chats.read.everywhere",
            Self::ChatsChangeEverywhere => "chats.change.everywhere",
            Self::IssuesRead => "issues.read",
            Self::IssuesChange => "issues.change",
            Self::IssuesReadEverywhere => "issues.read.everywhere",
            Self::IssuesChangeEverywhere => "issues.change.everywhere",
            Self::ArtifactsRead => "artifacts.read",
            Self::ArtifactsChange => "artifacts.change",
            Self::ArtifactsReadEverywhere => "artifacts.read.everywhere",
            Self::ArtifactsChangeEverywhere => "artifacts.change.everywhere",
            Self::RecordsRead => "records.read",
            Self::RecordsChange => "records.change",
            Self::WorkspaceChange => "workspace.change",
            Self::WorkspaceReadEverywhere => "workspace.read.everywhere",
            Self::WorkspaceChangeEverywhere => "workspace.change.everywhere",
            Self::DevicesReadEverywhere => "devices.read.everywhere",
            Self::DevicesChangeEverywhere => "devices.change.everywhere",
            Self::TerminalsReadEverywhere => "terminals.read.everywhere",
            Self::TerminalsChangeEverywhere => "terminals.change.everywhere",
            Self::SharingRead => "sharing.read",
            Self::SharingChange => "sharing.change",
            Self::SharingReadEverywhere => "sharing.read.everywhere",
            Self::SharingChangeEverywhere => "sharing.change.everywhere",
            Self::VoiceReadEverywhere => "voice.read.everywhere",
            Self::VoiceChangeEverywhere => "voice.change.everywhere",
            Self::UsageReadEverywhere => "usage.read.everywhere",
            Self::UsageChangeEverywhere => "usage.change.everywhere",
            Self::AgentsRead => "agents.read",
            Self::AgentsChangeEverywhere => "agents.change.everywhere",
            Self::ProjectsRead => "projects.read",
            Self::ProjectsChange => "projects.change",
            Self::ProjectsReadEverywhere => "projects.read.everywhere",
            Self::ProjectsChangeEverywhere => "projects.change.everywhere",
            Self::ComputeReadEverywhere => "compute.read.everywhere",
            Self::ComputeChangeEverywhere => "compute.change.everywhere",
            Self::Everything => "everything",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordCursor {
    pub revision: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecord {
    pub key: String,
    pub json: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<AppRecordCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordListResult {
    pub records: Vec<AppRecord>,
    pub cursor: AppRecordCursor,
    pub more: bool,
    pub restarted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordReadParams {
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<AppRecord>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordWriteParams {
    pub key: String,
    pub json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordWriteResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordDeleteParams {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordDeleteResult {
    pub deleted: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReferenceKind {
    #[serde(rename = "chat")]
    Chat,
}
impl ReferenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferenceOpenParams {
    pub kind: ReferenceKind,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferenceOpenResult {
    pub kind: ReferenceKind,
    pub conversation_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppRecordErrorCode {
    #[serde(rename = "app_record_conflict")]
    AppRecordConflict,
    #[serde(rename = "app_records_full")]
    AppRecordsFull,
}
impl AppRecordErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AppRecordConflict => "app_record_conflict",
            Self::AppRecordsFull => "app_records_full",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordConflict {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStarterParams {
    pub app_id: String,
    pub package_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<AppServerRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPackageResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<AppTransfer>,
    pub review: AppReview,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsReviewParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstallParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    pub reviewed_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppSetupView {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub trust: AppTrust,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstalledApp {
    pub app_id: String,
    pub package_version: String,
    pub digest: AppDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<AppSource>,
    pub views: Vec<AppView>,
    pub commands: Vec<AppCommand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversations: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<AppSetupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetMountedParams {
    pub request_id: String,
    pub app_id: String,
    pub sidebar: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPermissionsParams {
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPermissionsResult {
    pub requested: Vec<AppRight>,
    pub turned_off: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetPermissionParams {
    pub request_id: String,
    pub app_id: String,
    pub permission: AppRight,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetPermissionResult {
    pub request_id: String,
    pub turned_off: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetMountedResult {
    pub request_id: String,
    pub app: InstalledApp,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstallResult {
    pub request_id: String,
    pub app: InstalledApp,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUpdateParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUpdateResult {
    pub request_id: String,
    pub review: AppReview,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<InstalledApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<Vec<AppRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstalledResult {
    pub apps: Vec<InstalledApp>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsReadParams {
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppCatalogueEntry {
    pub app_id: String,
    pub name: String,
    pub package_version: String,
    pub digest: AppDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub trust: AppCatalogueTrust,
    pub requested_capabilities: Vec<AppRight>,
    pub desktop: Vec<AppDesktopRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<AppDigest>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppCatalogueTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
}
impl AppCatalogueTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsCatalogueResult {
    pub entries: Vec<AppCatalogueEntry>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsCatalogueReadParams {
    pub app_id: String,
    pub digest: AppDigest,
}
pub type AppDigest = String;
pub type AppSource = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsApproveVersionParams {
    pub request_id: String,
    pub app_id: String,
    pub digest: AppDigest,
    pub approved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsApproveVersionResult {
    pub request_id: String,
    pub changed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsBlockSourceParams {
    pub request_id: String,
    pub source: AppSource,
    pub blocked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsBlockSourceResult {
    pub request_id: String,
    pub ended: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUninstallParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUninstallResult {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsIssueCredentialParams {
    pub request_id: String,
    pub app_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsIssueCredentialResult {
    pub request_id: String,
    pub app_id: String,
    pub credential_id: String,
    pub credential: String,
    pub expires_at: u64,
    pub capabilities: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsRevokeCredentialsParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsRevokeCredentialsResult {
    pub request_id: String,
    pub app_id: String,
    pub revoked: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStopParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStopResult {
    pub request_id: String,
    pub app_id: String,
    pub stopped: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppTransfer {
    pub transfer_id: String,
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferBeginParams {
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferBeginResult {
    pub transfer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferWriteParams {
    pub transfer_id: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferWriteResult {
    pub received: u64,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferReadParams {
    pub transfer_id: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferReadResult {
    pub offset: u64,
    pub data: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppsErrorCode {
    #[serde(rename = "apps_not_configured")]
    AppsNotConfigured,
    #[serde(rename = "app_package_invalid")]
    AppPackageInvalid,
    #[serde(rename = "app_package_too_large")]
    AppPackageTooLarge,
    #[serde(rename = "app_review_stale")]
    AppReviewStale,
    #[serde(rename = "app_already_installed")]
    AppAlreadyInstalled,
    #[serde(rename = "apps_limit_reached")]
    AppsLimitReached,
    #[serde(rename = "app_not_installed")]
    AppNotInstalled,
    #[serde(rename = "apps_storage_unavailable")]
    AppsStorageUnavailable,
    #[serde(rename = "apps_audit_unavailable")]
    AppsAuditUnavailable,
    #[serde(rename = "app_requests_nothing")]
    AppRequestsNothing,
    #[serde(rename = "app_credential_conflict")]
    AppCredentialConflict,
    #[serde(rename = "app_credentials_unavailable")]
    AppCredentialsUnavailable,
    #[serde(rename = "app_conversations_unavailable")]
    AppConversationsUnavailable,
    #[serde(rename = "app_transfer_not_found")]
    AppTransferNotFound,
    #[serde(rename = "app_transfer_mismatch")]
    AppTransferMismatch,
    #[serde(rename = "app_transfer_capacity")]
    AppTransferCapacity,
    #[serde(rename = "app_blocked")]
    AppBlocked,
    #[serde(rename = "app_team_rules_full")]
    AppTeamRulesFull,
    #[serde(rename = "app_source_missing")]
    AppSourceMissing,
    #[serde(rename = "app_request_conflict")]
    AppRequestConflict,
    #[serde(rename = "app_permission_not_requested")]
    AppPermissionNotRequested,
}
impl AppsErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppReviewStale => "app_review_stale",
            Self::AppAlreadyInstalled => "app_already_installed",
            Self::AppsLimitReached => "apps_limit_reached",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppRequestsNothing => "app_requests_nothing",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppTransferMismatch => "app_transfer_mismatch",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppBlocked => "app_blocked",
            Self::AppTeamRulesFull => "app_team_rules_full",
            Self::AppSourceMissing => "app_source_missing",
            Self::AppRequestConflict => "app_request_conflict",
            Self::AppPermissionNotRequested => "app_permission_not_requested",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevokeParams {
    pub revision: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevokeResult {
    pub settled: bool,
    pub local_drained: bool,
    pub secret_deleted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_observation: Option<McpRemoteObservation>,
    pub evidence_acknowledged: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizationHeldDetails {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersListResult {
    pub complete: bool,
    pub revision: String,
    pub servers: Vec<McpServerListEntry>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerEnvEntry {
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub value: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerInput {
    pub kind: McpServerKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<McpServerEnvEntry>>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersSaveParams {
    pub revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_name: Option<String>,
    pub server: McpServerInput,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRemoveParams {
    pub revision: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersWriteResult {
    pub revision: String,
    pub live: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServerProblemCode {
    #[serde(rename = "too_many")]
    TooMany,
    #[serde(rename = "duplicate_name")]
    DuplicateName,
    #[serde(rename = "name")]
    Name,
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "arguments")]
    Arguments,
    #[serde(rename = "environment_name")]
    EnvironmentName,
    #[serde(rename = "reserved_environment_name")]
    ReservedEnvironmentName,
    #[serde(rename = "environment_value")]
    EnvironmentValue,
    #[serde(rename = "environment_value_missing")]
    EnvironmentValueMissing,
    #[serde(rename = "environment_name_repeated")]
    EnvironmentNameRepeated,
    #[serde(rename = "url")]
    Url,
    #[serde(rename = "duplicate_server_id")]
    DuplicateServerId,
}
impl McpServerProblemCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooMany => "too_many",
            Self::DuplicateName => "duplicate_name",
            Self::Name => "name",
            Self::Command => "command",
            Self::Arguments => "arguments",
            Self::EnvironmentName => "environment_name",
            Self::ReservedEnvironmentName => "reserved_environment_name",
            Self::EnvironmentValue => "environment_value",
            Self::EnvironmentValueMissing => "environment_value_missing",
            Self::EnvironmentNameRepeated => "environment_name_repeated",
            Self::Url => "url",
            Self::DuplicateServerId => "duplicate_server_id",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersInvalidDetails {
    pub problem: McpServerProblemCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevisionConflictDetails {
    pub revision: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuditUnavailableDetails {
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<McpServersErrorCode>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersConfigTooLargeDetails {
    pub revision: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersStorageUnavailableDetails {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersInspectParams {
    pub name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServersInspectCut {
    #[serde(rename = "tools")]
    Tools,
    #[serde(rename = "ui")]
    Ui,
    #[serde(rename = "bytes")]
    Bytes,
    #[serde(rename = "stopping")]
    Stopping,
}
impl McpServersInspectCut {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Ui => "ui",
            Self::Bytes => "bytes",
            Self::Stopping => "stopping",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpInspectedUi {
    pub uri: String,
    pub csp: McpUiCsp,
    pub permissions: McpUiPermissions,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpInspectedTool {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only_hint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destructive_hint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<McpInspectedUi>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersInspectResult {
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<McpServersInspectCut>,
    pub tools: Vec<McpInspectedTool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServersErrorCode {
    #[serde(rename = "mcp_servers_not_configured")]
    McpServersNotConfigured,
    #[serde(rename = "mcp_servers_invalid")]
    McpServersInvalid,
    #[serde(rename = "mcp_servers_reserved_name")]
    McpServersReservedName,
    #[serde(rename = "mcp_servers_not_found")]
    McpServersNotFound,
    #[serde(rename = "mcp_servers_revision_conflict")]
    McpServersRevisionConflict,
    #[serde(rename = "mcp_servers_busy")]
    McpServersBusy,
    #[serde(rename = "mcp_servers_config_invalid")]
    McpServersConfigInvalid,
    #[serde(rename = "mcp_servers_config_too_large")]
    McpServersConfigTooLarge,
    #[serde(rename = "mcp_servers_storage_unavailable")]
    McpServersStorageUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "mcp_servers_stopping")]
    McpServersStopping,
    #[serde(rename = "mcp_server_start_failed")]
    McpServerStartFailed,
    #[serde(rename = "mcp_server_timed_out")]
    McpServerTimedOut,
    #[serde(rename = "mcp_server_gone")]
    McpServerGone,
    #[serde(rename = "mcp_server_malformed")]
    McpServerMalformed,
    #[serde(rename = "mcp_server_remote_error")]
    McpServerRemoteError,
    #[serde(rename = "mcp_server_unreachable")]
    McpServerUnreachable,
    #[serde(rename = "mcp_server_unauthorized")]
    McpServerUnauthorized,
    #[serde(rename = "mcp_server_insufficient_scope")]
    McpServerInsufficientScope,
    #[serde(rename = "mcp_server_session_collision")]
    McpServerSessionCollision,
    #[serde(rename = "mcp_servers_authorization_held")]
    McpServersAuthorizationHeld,
    #[serde(rename = "mcp_servers_store_unavailable")]
    McpServersStoreUnavailable,
    #[serde(rename = "mcp_servers_registration_unsupported")]
    McpServersRegistrationUnsupported,
    #[serde(rename = "mcp_servers_discovery_failed")]
    McpServersDiscoveryFailed,
    #[serde(rename = "mcp_servers_authorization_incomplete")]
    McpServersAuthorizationIncomplete,
}
impl McpServersErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerSessionCollision => "mcp_server_session_collision",
            Self::McpServersAuthorizationHeld => "mcp_servers_authorization_held",
            Self::McpServersStoreUnavailable => "mcp_servers_store_unavailable",
            Self::McpServersRegistrationUnsupported => "mcp_servers_registration_unsupported",
            Self::McpServersDiscoveryFailed => "mcp_servers_discovery_failed",
            Self::McpServersAuthorizationIncomplete => "mcp_servers_authorization_incomplete",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerOption {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAsked {
    pub key: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub multi_select: bool,
    pub free_text: bool,
    pub required: bool,
    pub options: Vec<ConversationAnswerOption>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestion {
    pub question: String,
    pub execution_id: String,
    pub question_id: String,
    pub message: String,
    pub questions: Vec<ConversationAsked>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionChoice {
    pub key: String,
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_words: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerQuestionParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub question: String,
    pub question_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<ConversationQuestionChoice>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ApprovalMode {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "full")]
    Full,
}
impl ApprovalMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::Full => "full",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeChoice {
    pub id: ApprovalMode,
    pub name: String,
    pub description: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentModelOption {
    pub model_id: String,
    pub display_name: String,
    pub max_context_window_tokens: u64,
    pub reasoning: bool,
    pub image_input: bool,
    pub approval_modes: Vec<ApprovalModeChoice>,
    pub effort_levels: Vec<String>,
    pub fast_mode: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentOption {
    pub agent: String,
    pub default_model: String,
    pub models: Vec<AgentModelOption>,
    pub launch_source: AgentStartedSource,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentLaunchSource {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "mock")]
    Mock,
}
impl AgentLaunchSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentStartedSource {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "mock")]
    Mock,
    #[serde(rename = "mockMissing")]
    MockMissing,
}
impl AgentStartedSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
            Self::MockMissing => "mockMissing",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunchSourceChoice {
    pub agent: String,
    pub source: AgentLaunchSource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetLaunchSourceParams {
    pub request_id: String,
    pub agent: String,
    pub source: AgentLaunchSource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetLaunchSourceResult {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsApplyLaunchSourcesParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsApplyLaunchSourcesResult {
    pub restarting: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetUsageLimitAutoContinueParams {
    pub request_id: String,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetUsageLimitAutoContinueResult {
    pub request_id: String,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetNativeHooksParams {
    pub request_id: String,
    pub agent: NativeHooksAgent,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetNativeHooksResult {
    pub request_id: String,
    pub agent: NativeHooksAgent,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsListResult {
    pub agents: Vec<AgentOption>,
    pub default_agent: String,
    pub native_hooks: AgentsNativeHooks,
    pub launch_sources: Vec<AgentLaunchSourceChoice>,
    pub runtimes: Vec<AgentRuntimeStatus>,
    pub catalog: AgentCatalogStatus,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
pub type GatewayEpoch = String;
pub type CatalogSnapshotId = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentCatalogStatus {
    pub revision: u64,
    pub source: String,
    pub override_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_problem: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeState {
    #[serde(rename = "resolving")]
    Resolving,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "unresolved")]
    Unresolved,
    #[serde(rename = "outdated")]
    Outdated,
    #[serde(rename = "blocked")]
    Blocked,
    #[serde(rename = "shadowed")]
    Shadowed,
    #[serde(rename = "invalid")]
    Invalid,
    #[serde(rename = "managed")]
    Managed,
}
impl AgentRuntimeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolving => "resolving",
            Self::Ready => "ready",
            Self::Missing => "missing",
            Self::Unresolved => "unresolved",
            Self::Outdated => "outdated",
            Self::Blocked => "blocked",
            Self::Shadowed => "shadowed",
            Self::Invalid => "invalid",
            Self::Managed => "managed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeInvalidReason {
    #[serde(rename = "pinned_missing")]
    PinnedMissing,
    #[serde(rename = "not_regular_file")]
    NotRegularFile,
    #[serde(rename = "not_executable")]
    NotExecutable,
    #[serde(rename = "unsafe_folder")]
    UnsafeFolder,
    #[serde(rename = "temporary_folder")]
    TemporaryFolder,
    #[serde(rename = "unsupported_shim")]
    UnsupportedShim,
    #[serde(rename = "version_unreadable")]
    VersionUnreadable,
}
impl AgentRuntimeInvalidReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PinnedMissing => "pinned_missing",
            Self::NotRegularFile => "not_regular_file",
            Self::NotExecutable => "not_executable",
            Self::UnsafeFolder => "unsafe_folder",
            Self::TemporaryFolder => "temporary_folder",
            Self::UnsupportedShim => "unsupported_shim",
            Self::VersionUnreadable => "version_unreadable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeNote {
    pub kind: AgentRuntimeNoteKind,
    pub names: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeNoteKind {
    #[serde(rename = "anthropic_model_in_settings")]
    AnthropicModelInSettings,
    #[serde(rename = "provider_credentials_in_shell")]
    ProviderCredentialsInShell,
}
impl AgentRuntimeNoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnthropicModelInSettings => "anthropic_model_in_settings",
            Self::ProviderCredentialsInShell => "provider_credentials_in_shell",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeStatus {
    pub agent: String,
    pub state: AgentRuntimeState,
    pub provisional: bool,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<AgentRuntimeInvalidReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<AgentRuntimeNote>>,
    pub generation: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRuntimeStatusResult {
    pub agents: Vec<AgentRuntimeStatus>,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRecheckRuntimesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeGeneration {
    pub agent: String,
    pub generation: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRecheckRuntimesResult {
    pub generations: Vec<AgentRuntimeGeneration>,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetExecutablePathParams {
    pub agent: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub path: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetExecutablePathResult {
    pub status: AgentRuntimeStatus,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetEnabledParams {
    pub agent: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_digest: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetEnabledResult {
    pub agent: String,
    pub enabled: bool,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeCommandErrorCode {
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "agent_executable_invalid")]
    AgentExecutableInvalid,
    #[serde(rename = "rate_limited")]
    RateLimited,
    #[serde(rename = "agent_runtime_managed")]
    AgentRuntimeManaged,
    #[serde(rename = "agent_runtime_storage_failed")]
    AgentRuntimeStorageFailed,
    #[serde(rename = "agent_runtime_audit_failed")]
    AgentRuntimeAuditFailed,
    #[serde(rename = "conversations_not_configured")]
    ConversationsNotConfigured,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "not_a_catalog_agent")]
    NotACatalogAgent,
    #[serde(rename = "launch_changed")]
    LaunchChanged,
}
impl AgentRuntimeCommandErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RequestReused => "request_reused",
            Self::AgentExecutableInvalid => "agent_executable_invalid",
            Self::RateLimited => "rate_limited",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::NotACatalogAgent => "not_a_catalog_agent",
            Self::LaunchChanged => "launch_changed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentExecutableInvalidDetails {
    pub reason: AgentRuntimeInvalidReason,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeRateLimitedDetails {
    pub retry_after_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsNativeHooks {
    pub claude: NativeHooksChoice,
    pub codex: NativeHooksChoice,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsDescribeResult {
    pub agents: Vec<AgentDescription>,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunch {
    pub program: String,
    pub arguments: Vec<String>,
    pub launch_digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentDescription {
    pub name: String,
    pub kind: String,
    pub display_name: String,
    pub needs_sign_in: bool,
    pub account_kinds: Vec<AgentAccountKind>,
    pub credential: String,
    pub native_hooks: bool,
    pub has_mock: bool,
    pub own_sign_in: bool,
    pub terminal_sign_in: String,
    pub usage_limits: bool,
    pub offered_at_setup: bool,
    pub catalog_provider: String,
    pub model_maker: String,
    pub runs_team_profiles: bool,
    pub mark: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
    pub sign_in_art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_hint: Option<String>,
    pub terminal_apps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundled_entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundled_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer_default_model: Option<String>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<AgentLaunch>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountKind {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "folder")]
    Folder,
    #[serde(rename = "apiKey")]
    ApiKey,
}
impl AgentAccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Folder => "folder",
            Self::ApiKey => "apiKey",
        }
    }
}
pub type AgentAccountId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountState {
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "removing")]
    Removing,
}
impl AgentAccountState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Removing => "removing",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountSignIn {
    #[serde(rename = "signedIn")]
    SignedIn,
    #[serde(rename = "signedOut")]
    SignedOut,
    #[serde(rename = "unknown")]
    Unknown,
}
impl AgentAccountSignIn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedIn => "signedIn",
            Self::SignedOut => "signedOut",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccount {
    pub id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
    pub state: AgentAccountState,
    pub sign_in: AgentAccountSignIn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_expires_at: Option<u64>,
    pub is_default: bool,
    pub revision: u64,
    pub key_set: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountListResult {
    pub accounts: Vec<AgentAccount>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountAddParams {
    pub request_id: String,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountRenameParams {
    pub id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountRemoveParams {
    pub id: AgentAccountId,
    pub agent: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSignInCommandParams {
    pub id: AgentAccountId,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSignInCommandResult {
    pub program: String,
    pub args: Vec<String>,
    pub environment: Vec<AgentAccountVariable>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountVariable {
    pub name: String,
    pub value: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSetKeyParams {
    pub request_id: String,
    pub id: AgentAccountId,
    pub agent: String,
    pub key: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSetDefaultParams {
    pub id: AgentAccountId,
    pub agent: String,
}
pub type FollowId = String;
pub type FollowPlace = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsStopParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsChanged {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<serde_json::Value>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowRefusal {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsEnded {
    pub follow_id: FollowId,
    pub again: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<FollowRefusal>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum FollowErrorCode {
    #[serde(rename = "follow_limit_reached")]
    FollowLimitReached,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "issue_not_permitted")]
    IssueNotPermitted,
}
impl FollowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetApprovalModeParams {
    pub conversation_id: String,
    pub request_id: String,
    pub mode: ApprovalMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetApprovalModeResult {
    pub request_id: String,
    pub mode: ApprovalMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeChange {
    pub request_id: String,
    pub requested_mode: ApprovalMode,
    pub status: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordScope {
    pub receiver: String,
    pub origin: String,
    pub stream: String,
    pub incarnation: String,
    pub schema: String,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordPageRequest {
    pub scope: RecordScope,
    pub after: String,
    pub target: String,
    pub max_records: u64,
    pub max_payload_bytes: u64,
    pub max_record_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordWireRecord {
    pub position: String,
    pub id: String,
    pub payload: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsHeadParams {
    pub conversation_id: String,
    pub access_epoch: String,
    pub receiver_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsPageParams {
    pub conversation_id: String,
    pub access_epoch: String,
    pub request: RecordPageRequest,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsPageResult {
    pub request: RecordPageRequest,
    pub records: Vec<RecordWireRecord>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueEntryKey {
    pub creation: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueDescriptor {
    pub key: CatalogueEntryKey,
    pub revision: String,
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CataloguePass {
    pub scope: RecordScope,
    pub completed: String,
    pub boundary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CatalogueEntryKey>,
    pub generation: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueManifestRequest {
    pub pass: CataloguePass,
    pub max_entries: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueHeadParams {
    pub receiver_id: String,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueManifestParams {
    pub request: CatalogueManifestRequest,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueManifestResult {
    pub request: CatalogueManifestRequest,
    pub entries: Vec<CatalogueDescriptor>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueResolveParams {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub max_payload_bytes: u64,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueResolveResult {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub entry: CatalogueDescriptor,
    pub payload: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneEndpointParams {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneOwnerSource {
    pub owner_id: String,
    pub organization_id: String,
    pub membership_id: String,
    pub audience: String,
    pub credential_id: String,
    pub resource_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneConsent {
    pub class: String,
    pub grants: Vec<CredentialGrantDto>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneDiscovery {
    pub source: PhoneOwnerSource,
    pub native_endpoint: String,
    pub gateway_key: Vec<u64>,
    pub consent: PhoneConsent,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneOriginal {
    pub request_id: Vec<u64>,
    pub discovery: PhoneDiscovery,
    pub device_key: [u8; DeviceKey::LENGTH],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAuthorizeParams {
    pub original: PhoneOriginal,
    pub signature: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneStatusParams {
    pub request_id: Vec<u64>,
    pub original_digest: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAuthorizationStatus {
    pub original: PhoneOriginal,
    pub original_digest: Vec<u64>,
    pub invitation_id: [u8; InvitationId::LENGTH],
    pub consent_id: [u8; ConsentIntentId::LENGTH],
    pub generation: u64,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub phase: PairingOwnerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<PairingReceiver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<PairingTerminal>,
    pub cleanup_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_stopped: Option<PairingActivationStop>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingEnrollee {
    #[serde(rename = "device")]
    Device,
    #[serde(rename = "ownerPhone")]
    OwnerPhone,
    #[serde(rename = "gateway")]
    Gateway,
}
impl PairingEnrollee {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::OwnerPhone => "ownerPhone",
            Self::Gateway => "gateway",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingCreateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_person: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enrollee: Option<PairingEnrollee>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingInvitationParams {
    pub invitation_id: [u8; InvitationId::LENGTH],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingApproveParams {
    pub invitation_id: [u8; InvitationId::LENGTH],
    pub device_key: [u8; DeviceKey::LENGTH],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingOwnerPhase {
    #[serde(rename = "available")]
    Available,
    #[serde(rename = "claimed")]
    Claimed,
    #[serde(rename = "approved")]
    Approved,
    #[serde(rename = "staging")]
    Staging,
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "terminal")]
    Terminal,
}
impl PairingOwnerPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Claimed => "claimed",
            Self::Approved => "approved",
            Self::Staging => "staging",
            Self::Active => "active",
            Self::Terminal => "terminal",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTerminalCause {
    #[serde(rename = "credential_revoked")]
    CredentialRevoked,
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "restarted")]
    Restarted,
}
impl PairingTerminalCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CredentialRevoked => "credential_revoked",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Restarted => "restarted",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingInitiatorKind {
    #[serde(rename = "local_operator")]
    LocalOperator,
    #[serde(rename = "principal")]
    Principal,
    #[serde(rename = "device")]
    Device,
    #[serde(rename = "system")]
    System,
}
impl PairingInitiatorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalOperator => "local_operator",
            Self::Principal => "principal",
            Self::Device => "device",
            Self::System => "system",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingInitiator {
    pub kind: PairingInitiatorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_key: Option<[u8; DeviceKey::LENGTH]>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingTerminal {
    pub cause: PairingTerminalCause,
    pub initiator: PairingInitiator,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingReceiver {
    pub receiver_id: String,
    pub access_epoch: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingOwnerStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_person: Option<bool>,
    pub invitation_id: [u8; InvitationId::LENGTH],
    pub consent_id: [u8; ConsentIntentId::LENGTH],
    pub generation: u64,
    pub class: String,
    pub grant: CredentialGrantDto,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub phase: PairingOwnerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_device_key: Option<[u8; DeviceKey::LENGTH]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<PairingReceiver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<PairingTerminal>,
    pub cleanup_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introduction: Option<PairingIntroduction>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingIntroduction {
    pub source: String,
    pub device_name: String,
    pub platform: String,
    pub phone_key: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingWaiting {
    pub items: Vec<PairingOwnerStatus>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingActivationStop {
    #[serde(rename = "retryable")]
    Retryable,
    #[serde(rename = "permanent")]
    Permanent,
}
impl PairingActivationStop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retryable => "retryable",
            Self::Permanent => "permanent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingApproveResult {
    pub status: PairingOwnerStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_stopped: Option<PairingActivationStop>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingCreateResult {
    pub code: String,
    pub status: PairingOwnerStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingPendingResult {
    pub complete: bool,
    pub items: Vec<PairingOwnerStatus>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetLinkingParams {
    pub enabled: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingLinkingApply {
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "restarting")]
    Restarting,
}
impl PairingLinkingApply {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Restarting => "restarting",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetLinkingResult {
    pub enabled: bool,
    pub applies: PairingLinkingApply,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTunnelMode {
    #[serde(rename = "quick")]
    Quick,
    #[serde(rename = "named")]
    Named,
}
impl PairingTunnelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Named => "named",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetTunnelParams {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<PairingTunnelMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetTunnelResult {
    pub enabled: bool,
    pub mode: PairingTunnelMode,
    pub applies: PairingLinkingApply,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTunnelStatus {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "failed")]
    Failed,
}
impl PairingTunnelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingTunnelResult {
    pub enabled: bool,
    pub mode: PairingTunnelMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    pub has_token: bool,
    pub ingress: String,
    pub status: PairingTunnelStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceMachine {
    pub hostname: String,
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub cpus: u64,
    pub cpu_permille: u64,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_used_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disks: Option<Vec<DeviceDisk>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceDisk {
    pub mount: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DevicesListResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<DeviceMachine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProjectBinding {
    pub project_id: String,
    pub provider_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderCloseParams {
    pub project_id: String,
    pub provider_source_version: u64,
    pub issue_id: String,
    pub close_token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderCloseOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "conflict")]
    Conflict,
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unapplied")]
    Unapplied,
}
impl ProviderCloseOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
            Self::Unapplied => "unapplied",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderCloseResult {
    pub outcome: ProviderCloseOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProbeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<ProviderProjectBinding>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProbeResult {
    pub readable: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerActivityResult {
    pub busy: bool,
    pub running_conversations: u64,
    pub background_commands: u64,
    pub app_calls: u64,
    pub open_terminals: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerDrainResult {
    pub drained: bool,
    pub activity: ServerActivityResult,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserLoginCodeResult {
    pub code: String,
    pub credential_id: String,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerReachResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub tunnel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingErrorCode {
    #[serde(rename = "pairing_not_configured")]
    PairingNotConfigured,
    #[serde(rename = "pairing_not_found")]
    PairingNotFound,
    #[serde(rename = "pairing_slot_occupied")]
    PairingSlotOccupied,
    #[serde(rename = "pairing_capacity")]
    PairingCapacity,
    #[serde(rename = "pairing_conflict")]
    PairingConflict,
    #[serde(rename = "pairing_ineligible")]
    PairingIneligible,
    #[serde(rename = "pairing_busy")]
    PairingBusy,
    #[serde(rename = "pairing_unavailable")]
    PairingUnavailable,
    #[serde(rename = "pairing_address_in_use")]
    PairingAddressInUse,
    #[serde(rename = "pairing_audit_unavailable")]
    PairingAuditUnavailable,
    #[serde(rename = "pairing_linking_off")]
    PairingLinkingOff,
    #[serde(rename = "pairing_tunnel_incomplete")]
    PairingTunnelIncomplete,
}
impl PairingErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
            Self::PairingCapacity => "pairing_capacity",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::PairingAuditUnavailable => "pairing_audit_unavailable",
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::PairingTunnelIncomplete => "pairing_tunnel_incomplete",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAccount {
    pub id: u64,
    pub login: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubConnectState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connecting")]
    Connecting,
    #[serde(rename = "connected")]
    Connected,
}
impl GithubConnectState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubConnectEnd {
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "rejected")]
    Rejected,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "store_unavailable")]
    StoreUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl GithubConnectEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Rejected => "rejected",
            Self::Unreachable => "unreachable",
            Self::StoreUnavailable => "store_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubLiveEvents {
    pub enabled: bool,
    pub repositories: u64,
    pub gaps: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubLiveEventsParams {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_gaps: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubConnection {
    pub state: GithubConnectState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_events: Option<GithubLiveEvents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<GithubAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<GithubCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<GithubConnectEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unrecorded: Option<bool>,
    pub install_url: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubErrorCode {
    #[serde(rename = "github_not_configured")]
    GithubNotConfigured,
    #[serde(rename = "github_unreachable")]
    GithubUnreachable,
    #[serde(rename = "github_rejected")]
    GithubRejected,
    #[serde(rename = "github_storage_unavailable")]
    GithubStorageUnavailable,
    #[serde(rename = "github_audit_unavailable")]
    GithubAuditUnavailable,
    #[serde(rename = "github_live_unavailable")]
    GithubLiveUnavailable,
    #[serde(rename = "github_live_capacity")]
    GithubLiveCapacity,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "github_not_connected")]
    GithubNotConnected,
}
impl GithubErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveCapacity => "github_live_capacity",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubRepository {
    pub id: u64,
    pub full_name: String,
    pub private: bool,
    pub archived: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubRepositoriesResult {
    pub repositories: Vec<GithubRepository>,
    pub complete: bool,
    pub install_url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repositories: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedCheckRun {
    pub name: String,
    pub status: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedIssue {
    pub number: u64,
    pub repository: String,
    pub title: String,
    pub body: String,
    pub state: String,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    pub author: String,
    pub comments: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_pr: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedPull {
    pub number: u64,
    pub repository: String,
    pub title: String,
    pub body: String,
    pub state: String,
    pub review: String,
    pub reviewers: Vec<String>,
    pub checks: String,
    pub check_runs: Vec<GithubFeedCheckRun>,
    pub author: String,
    pub branch: String,
    pub base: String,
    pub additions: u64,
    pub deletions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_issue: Option<u64>,
    pub has_conflicts: bool,
    pub comments: u64,
    pub labels: Vec<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedResult {
    pub viewer_login: String,
    pub repositories: Vec<String>,
    pub issues: Vec<GithubFeedIssue>,
    pub pull_requests: Vec<GithubFeedPull>,
    pub truncated: bool,
    pub fetched_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCommentsParams {
    pub repository: String,
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedComment {
    pub id: u64,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_avatar_url: Option<String>,
    pub body: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub likes_count: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCommentsResult {
    pub comments: Vec<GithubFeedComment>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddCommentParams {
    pub repository: String,
    pub number: u64,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddCommentResult {
    pub comment: GithubFeedComment,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubReactCommentParams {
    pub repository: String,
    pub comment_id: u64,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubReactCommentResult {
    pub id: u64,
    pub content: String,
    pub created: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubUnreactCommentParams {
    pub repository: String,
    pub comment_id: u64,
    pub reaction_id: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubUnreactCommentResult {
    pub removed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerEnrollParams {
    pub address: String,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerForgetParams {
    pub peer_key: [u8; DeviceKey::LENGTH],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerRelayParams {
    pub peer_key: [u8; DeviceKey::LENGTH],
    #[serde(deserialize_with = "Option::deserialize")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerFollowParams {
    pub peer_key: [u8; DeviceKey::LENGTH],
    pub conversations: Vec<String>,
    pub keep_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerFollowResult {
    pub peer_key: [u8; DeviceKey::LENGTH],
    pub conversations: Vec<String>,
    pub keep_bytes: u64,
    pub replica_reset: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerPhase {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "revoked")]
    Revoked,
    #[serde(rename = "unreadable")]
    Unreadable,
}
impl PeerPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Revoked => "revoked",
            Self::Unreadable => "unreadable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGateway {
    pub peer_key: [u8; DeviceKey::LENGTH],
    pub phase: PeerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync: Option<PeerSync>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerSyncState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "synced")]
    Synced,
    #[serde(rename = "syncing")]
    Syncing,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "away")]
    Away,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "quota")]
    Quota,
}
impl PeerSyncState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Synced => "synced",
            Self::Syncing => "syncing",
            Self::Unreachable => "unreachable",
            Self::Away => "away",
            Self::Failed => "failed",
            Self::Quota => "quota",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerSync {
    pub state: PeerSyncState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversations: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerListResult {
    pub items: Vec<PeerGateway>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerErrorCode {
    #[serde(rename = "peer_not_configured")]
    PeerNotConfigured,
    #[serde(rename = "peer_not_found")]
    PeerNotFound,
    #[serde(rename = "peer_exists")]
    PeerExists,
    #[serde(rename = "peer_capacity")]
    PeerCapacity,
    #[serde(rename = "peer_busy")]
    PeerBusy,
    #[serde(rename = "peer_unreachable")]
    PeerUnreachable,
    #[serde(rename = "peer_invitation_refused")]
    PeerInvitationRefused,
    #[serde(rename = "peer_wrong_invitation")]
    PeerWrongInvitation,
    #[serde(rename = "peer_own_gateway")]
    PeerOwnGateway,
    #[serde(rename = "peer_unavailable")]
    PeerUnavailable,
    #[serde(rename = "peer_audit_unavailable")]
    PeerAuditUnavailable,
}
impl PeerErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerExists => "peer_exists",
            Self::PeerCapacity => "peer_capacity",
            Self::PeerBusy => "peer_busy",
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}
pub type ConversationSubscriptionId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationViewCursor {
    pub incarnation: String,
    pub position: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationViewCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeResult {
    pub subscription_id: ConversationSubscriptionId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUnsubscribeParams {
    pub subscription_id: ConversationSubscriptionId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationViewed {
    pub subscription_id: ConversationSubscriptionId,
    pub cursor: ConversationViewCursor,
    pub view: ConversationView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListed {
    pub subscription_id: ConversationSubscriptionId,
    pub replace: bool,
    pub conversations: Vec<ConversationSummary>,
    pub removed: Vec<String>,
    pub complete: bool,
    pub server_now_ms: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationSubscriptionEndReason {
    #[serde(rename = "lagging")]
    Lagging,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "source_closed")]
    SourceClosed,
    #[serde(rename = "too_large")]
    TooLarge,
}
impl ConversationSubscriptionEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lagging => "lagging",
            Self::Refused => "refused",
            Self::SourceClosed => "source_closed",
            Self::TooLarge => "too_large",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscriptionEnded {
    pub subscription_id: ConversationSubscriptionId,
    pub reason: ConversationSubscriptionEndReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_event_cursor: Option<ConversationEventCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_delivered: Option<ConversationViewCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantStreamCursor {
    pub incarnation: String,
    pub position: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsSubscribeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<GrantStreamCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_live_page: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsSubscribeResult {
    pub subscription_id: ConversationSubscriptionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_page: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsPageParams {
    pub subscription_id: ConversationSubscriptionId,
    pub snapshot_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<GrantStreamCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsUnsubscribeParams {
    pub subscription_id: ConversationSubscriptionId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantFrameEntry {
    pub conversation_id: String,
    pub absent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_revision: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantsChanged {
    pub subscription_id: ConversationSubscriptionId,
    pub cursor: GrantStreamCursor,
    pub complete: bool,
    pub replaces: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    pub grants: Vec<GrantFrameEntry>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationSubscriptionErrorCode {
    #[serde(rename = "subscription_capacity")]
    SubscriptionCapacity,
    #[serde(rename = "subscription_duplicate")]
    SubscriptionDuplicate,
    #[serde(rename = "unknown_subscription")]
    UnknownSubscription,
    #[serde(rename = "cursor_ahead")]
    CursorAhead,
    #[serde(rename = "incarnation_changed")]
    IncarnationChanged,
    #[serde(rename = "grant_log_floor")]
    GrantLogFloor,
}
impl ConversationSubscriptionErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SubscriptionCapacity => "subscription_capacity",
            Self::SubscriptionDuplicate => "subscription_duplicate",
            Self::UnknownSubscription => "unknown_subscription",
            Self::CursorAhead => "cursor_ahead",
            Self::IncarnationChanged => "incarnation_changed",
            Self::GrantLogFloor => "grant_log_floor",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageDelivery {
    #[serde(rename = "record_only")]
    RecordOnly,
    #[serde(rename = "next_turn")]
    NextTurn,
}
impl ConversationMessageDelivery {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RecordOnly => "record_only",
            Self::NextTurn => "next_turn",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageState {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "assigned")]
    Assigned,
    #[serde(rename = "retired")]
    Retired,
}
impl ConversationMessageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recorded => "recorded",
            Self::Pending => "pending",
            Self::Assigned => "assigned",
            Self::Retired => "retired",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageRetiredReason {
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "permission_lost")]
    PermissionLost,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
impl ConversationMessageRetiredReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::PermissionLost => "permission_lost",
            Self::Withdrawn => "withdrawn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentPlan {
    pub version: String,
    pub execution_id: String,
    pub steps: Vec<ConversationPlanStep>,
    pub running: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPlanStep {
    pub text: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUnreadable {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationNote {
    pub message_id: String,
    pub text: String,
    pub accepted_at_ms: u64,
    pub delivery: ConversationMessageDelivery,
    pub delivery_state: ConversationMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    pub author: ConversationNoteAuthor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationNoteAuthorKind {
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "grant")]
    Grant,
    #[serde(rename = "agent")]
    Agent,
}
impl ConversationNoteAuthorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Grant => "grant",
            Self::Agent => "agent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationNoteAuthor {
    pub kind: ConversationNoteAuthorKind,
    pub surface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationHandoff {
    pub handoff_id: String,
    pub kind: String,
    pub at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<ConversationHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<ConversationHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<Vec<ConversationCarriedTurn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_turns: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationHandoffAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCarriedTurn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageParams {
    pub conversation_id: String,
    pub request_id: String,
    pub text: String,
    pub delivery: ConversationMessageDelivery,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageReceipt {
    pub request_id: String,
    pub message_id: String,
    pub accepted_at_ms: u64,
    pub delivery_state: ConversationMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageStatusParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageStatusResult {
    pub found: bool,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_state: Option<ConversationMessageState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionRuleEffect {
    #[serde(rename = "allow")]
    Allow,
    #[serde(rename = "deny")]
    Deny,
}
impl PermissionRuleEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    pub effect: PermissionRuleEffect,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionRulesParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionRulesResult {
    pub request_id: String,
    pub rules: Vec<PermissionRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRevokePermissionRuleParams {
    pub request_id: String,
    pub rule_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRevokePermissionRuleResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionReviewNotice {
    pub conversation_id: String,
    pub execution_id: String,
    pub permission_id: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionReviewWaiting {
    pub reviews: Vec<PermissionReviewNotice>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationEventKind {
    #[serde(rename = "turn.accepted")]
    TurnAccepted,
    #[serde(rename = "turn.started")]
    TurnStarted,
    #[serde(rename = "turn.ended")]
    TurnEnded,
    #[serde(rename = "tool.updated")]
    ToolUpdated,
    #[serde(rename = "state.changed")]
    StateChanged,
}
impl ConversationEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TurnAccepted => "turn.accepted",
            Self::TurnStarted => "turn.started",
            Self::TurnEnded => "turn.ended",
            Self::ToolUpdated => "tool.updated",
            Self::StateChanged => "state.changed",
        }
    }
}
pub type ConversationEventCursor = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEvent {
    pub id: ConversationEventCursor,
    pub cursor: ConversationEventCursor,
    pub kind: ConversationEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeEventsParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationEventCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<ConversationEventKind>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEvents {
    pub subscription_id: ConversationSubscriptionId,
    pub cursor: ConversationEventCursor,
    pub events: Vec<ConversationEvent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetModelParams {
    pub conversation_id: String,
    pub request_id: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStartFreshParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSwitchAgentParams {
    pub conversation_id: String,
    pub request_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationForkParams {
    pub conversation_id: String,
    pub request_id: String,
    pub source_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetModelResult {
    pub request_id: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
    pub effect: ModelChangeEffect,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelChangeEffect {
    #[serde(rename = "subsequentResponses")]
    SubsequentResponses,
    #[serde(rename = "nextTurn")]
    NextTurn,
}
impl ModelChangeEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SubsequentResponses => "subsequentResponses",
            Self::NextTurn => "nextTurn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChange {
    pub request_id: String,
    pub status: String,
    pub requested_model: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceArrangement {
    #[serde(rename = "columns")]
    Columns,
    #[serde(rename = "sidebar")]
    Sidebar,
}
impl WorkspaceArrangement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Columns => "columns",
            Self::Sidebar => "sidebar",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceShowing {
    #[serde(rename = "panes")]
    Panes,
    #[serde(rename = "agents")]
    Agents,
    #[serde(rename = "widget")]
    Widget,
}
impl WorkspaceShowing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
            Self::Widget => "widget",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceWidget {
    pub plugin: String,
    pub id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspacePaneKind {
    #[serde(rename = "conversation")]
    Conversation,
    #[serde(rename = "draft")]
    Draft,
    #[serde(rename = "widget")]
    Widget,
    #[serde(rename = "terminal")]
    Terminal,
    #[serde(rename = "app")]
    App,
}
impl WorkspacePaneKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Conversation => "conversation",
            Self::Draft => "draft",
            Self::Widget => "widget",
            Self::Terminal => "terminal",
            Self::App => "app",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceAppView {
    pub app_id: String,
    pub view: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePaneItem {
    pub kind: WorkspacePaneKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<WorkspaceAppView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePane {
    pub height_percent: u64,
    pub focused: bool,
    pub item: WorkspacePaneItem,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceColumn {
    pub width_percent: u64,
    pub panes: Vec<WorkspacePane>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePanel {
    pub open: bool,
    pub tabs: Vec<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<WorkspaceWidget>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceWindow {
    pub arrangement: WorkspaceArrangement,
    pub sidebar: bool,
    pub session_list: bool,
    pub showing: WorkspaceShowing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    pub panel: WorkspacePanel,
    pub columns: Vec<WorkspaceColumn>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ChannelErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "forbidden")]
    Forbidden,
    #[serde(rename = "conversations_not_configured")]
    ConversationsNotConfigured,
    #[serde(rename = "channel_folder_not_found")]
    ChannelFolderNotFound,
    #[serde(rename = "channel_folder_not_a_directory")]
    ChannelFolderNotADirectory,
    #[serde(rename = "channel_folder_refused")]
    ChannelFolderRefused,
    #[serde(rename = "channel_resource_not_found")]
    ChannelResourceNotFound,
    #[serde(rename = "channel_limit_reached")]
    ChannelLimitReached,
    #[serde(rename = "channel_request_conflict")]
    ChannelRequestConflict,
    #[serde(rename = "channel_storage_unavailable")]
    ChannelStorageUnavailable,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "channel_issues_source_not_found")]
    ChannelIssuesSourceNotFound,
    #[serde(rename = "channel_issues_source_not_connected")]
    ChannelIssuesSourceNotConnected,
    #[serde(rename = "channel_issues_source_unauthorized")]
    ChannelIssuesSourceUnauthorized,
    #[serde(rename = "channel_issues_source_unreachable")]
    ChannelIssuesSourceUnreachable,
    #[serde(rename = "place_changed")]
    PlaceChanged,
    #[serde(rename = "box_not_found")]
    BoxNotFound,
    #[serde(rename = "channel_folder_too_large")]
    ChannelFolderTooLarge,
    #[serde(rename = "channel_copy_gone")]
    ChannelCopyGone,
    #[serde(rename = "channel_copy_mismatch")]
    ChannelCopyMismatch,
    #[serde(rename = "channel_holds_issues")]
    ChannelHoldsIssues,
    #[serde(rename = "owner_required")]
    OwnerRequired,
    #[serde(rename = "profile_not_usable")]
    ProfileNotUsable,
}
impl ChannelErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Forbidden => "forbidden",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ChannelFolderNotFound => "channel_folder_not_found",
            Self::ChannelFolderNotADirectory => "channel_folder_not_a_directory",
            Self::ChannelFolderRefused => "channel_folder_refused",
            Self::ChannelResourceNotFound => "channel_resource_not_found",
            Self::ChannelLimitReached => "channel_limit_reached",
            Self::ChannelRequestConflict => "channel_request_conflict",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::ChannelIssuesSourceNotFound => "channel_issues_source_not_found",
            Self::ChannelIssuesSourceNotConnected => "channel_issues_source_not_connected",
            Self::ChannelIssuesSourceUnauthorized => "channel_issues_source_unauthorized",
            Self::ChannelIssuesSourceUnreachable => "channel_issues_source_unreachable",
            Self::PlaceChanged => "place_changed",
            Self::BoxNotFound => "box_not_found",
            Self::ChannelFolderTooLarge => "channel_folder_too_large",
            Self::ChannelCopyGone => "channel_copy_gone",
            Self::ChannelCopyMismatch => "channel_copy_mismatch",
            Self::ChannelHoldsIssues => "channel_holds_issues",
            Self::OwnerRequired => "owner_required",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Channel {
    pub owner: WorkOwner,
    pub channel_id: String,
    pub name: String,
    pub folder: String,
    pub folder_made: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub agent: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub model: Option<String>,
    pub approval_mode: ApprovalMode,
    pub notes: String,
    pub created_at_ms: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub coordinator_conversation_id: Option<String>,
    pub coordinator_on: bool,
    pub place: ChannelPlace,
    #[serde(deserialize_with = "Option::deserialize")]
    pub twin_of: Option<ChannelTwinOf>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelTwin {
    pub r#box: String,
    pub channel: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelPlace {
    pub version: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home_box: Option<String>,
    pub twins: Vec<ChannelTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelTwinOf {
    pub gateway: String,
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelCreateParams {
    pub request_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub agent: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resources: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issues: Option<IssueSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_of: Option<ChannelTwinOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkOwner {
    pub kind: String,
    pub id: String,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelCreateResult {
    pub channel: Channel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issues: Option<IssueSourceView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetCoordinatorParams {
    pub request_id: String,
    pub channel_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetCoordinatorResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetDefaultsParams {
    pub request_id: String,
    pub channel_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetDefaultsResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetHomeParams {
    pub request_id: String,
    pub channel_id: String,
    pub expected_version: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home: Option<ChannelTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetHomeResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPackParams {
    pub request_id: String,
    pub channel_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPack {
    pub size: u64,
    pub digest: String,
    pub history: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPackResult {
    pub pack: ChannelFolderPack,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderReadParams {
    pub channel_id: String,
    pub digest: String,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderReadResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIconParams {
    pub channel_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIcon {
    pub media_type: String,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIconResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub icon: Option<ChannelIcon>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderSeedParams {
    pub request_id: String,
    pub channel_id: String,
    pub digest: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderSeedResult {
    pub received: u64,
    pub seeded: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelListResult {
    pub channels: Vec<Channel>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePublishParams {
    pub window_id: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WorkspaceWindow>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePublishResult {
    pub revision: u64,
    pub applied: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceActionKind {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "session_list")]
    SessionList,
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "panel_tab")]
    PanelTab,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "open_conversation")]
    OpenConversation,
    #[serde(rename = "focus_pane")]
    FocusPane,
    #[serde(rename = "close_pane")]
    ClosePane,
}
impl WorkspaceActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenConversation => "open_conversation",
            Self::FocusPane => "focus_pane",
            Self::ClosePane => "close_pane",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceArrangeKind {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "session_list")]
    SessionList,
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "panel_tab")]
    PanelTab,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "open_conversation")]
    OpenConversation,
    #[serde(rename = "focus_pane")]
    FocusPane,
}
impl WorkspaceArrangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenConversation => "open_conversation",
            Self::FocusPane => "focus_pane",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceView {
    #[serde(rename = "panes")]
    Panes,
    #[serde(rename = "agents")]
    Agents,
}
impl WorkspaceView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceOpenPlace {
    #[serde(rename = "beside")]
    Beside,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "below")]
    Below,
    #[serde(rename = "here")]
    Here,
}
impl WorkspaceOpenPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Beside => "beside",
            Self::Right => "right",
            Self::Below => "below",
            Self::Here => "here",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceAction {
    pub kind: WorkspaceActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkspaceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WorkspaceOpenPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceArrangeAction {
    pub kind: WorkspaceArrangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkspaceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WorkspaceOpenPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceCommand {
    pub window_id: String,
    pub command_id: u64,
    pub action: WorkspaceAction,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceAnswerOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "refused")]
    Refused,
}
impl WorkspaceAnswerOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::Refused => "refused",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceCommandRefusal {
    #[serde(rename = "conversation_not_listed")]
    ConversationNotListed,
    #[serde(rename = "not_on_screen")]
    NotOnScreen,
    #[serde(rename = "tab_not_found")]
    TabNotFound,
    #[serde(rename = "no_session_list")]
    NoSessionList,
    #[serde(rename = "no_chat_focused")]
    NoChatFocused,
    #[serde(rename = "no_room")]
    NoRoom,
    #[serde(rename = "covered")]
    Covered,
}
impl WorkspaceCommandRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConversationNotListed => "conversation_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoChatFocused => "no_chat_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceAnswerParams {
    pub window_id: String,
    pub command_id: u64,
    pub outcome: WorkspaceAnswerOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<WorkspaceCommandRefusal>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceAnswerResult {
    pub settled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceOpenWindow {
    pub window_id: String,
    pub revision: u64,
    pub window: WorkspaceWindow,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceReadResult {
    pub windows: Vec<WorkspaceOpenWindow>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceArrangeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<String>,
    pub action: WorkspaceArrangeAction,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceClosePaneParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<String>,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceControlResult {
    pub window_id: String,
    pub revision: u64,
    pub changed: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultState {
    #[serde(rename = "unconfigured")]
    Unconfigured,
    #[serde(rename = "locked")]
    Locked,
    #[serde(rename = "unlocked")]
    Unlocked,
}
impl VaultState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Locked => "locked",
            Self::Unlocked => "unlocked",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultStatus {
    pub state: VaultState,
    pub short_password: bool,
    pub retry_after_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_code_set_at: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultPassphraseChangeState {
    #[serde(rename = "locked")]
    Locked,
}
impl VaultPassphraseChangeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPassphraseChangeStatus {
    pub state: VaultPassphraseChangeState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPassphraseParams {
    pub passphrase: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRecoveryCode {
    pub code: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRecoveryCodeParams {
    pub code: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultErrorCode {
    #[serde(rename = "vault_unavailable")]
    VaultUnavailable,
    #[serde(rename = "vault_forbidden")]
    VaultForbidden,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "vault_passphrase_policy")]
    VaultPassphrasePolicy,
    #[serde(rename = "vault_wrong_passphrase")]
    VaultWrongPassphrase,
    #[serde(rename = "vault_busy")]
    VaultBusy,
    #[serde(rename = "vault_cooldown")]
    VaultCooldown,
    #[serde(rename = "vault_session_closed")]
    VaultSessionClosed,
    #[serde(rename = "vault_session_owned")]
    VaultSessionOwned,
    #[serde(rename = "vault_already_configured")]
    VaultAlreadyConfigured,
    #[serde(rename = "vault_capacity")]
    VaultCapacity,
    #[serde(rename = "vault_audit_unavailable")]
    VaultAuditUnavailable,
    #[serde(rename = "vault_migration_unavailable")]
    VaultMigrationUnavailable,
    #[serde(rename = "vault_change_unchanged")]
    VaultChangeUnchanged,
    #[serde(rename = "vault_change_unchanged_audit_unavailable")]
    VaultChangeUnchangedAuditUnavailable,
    #[serde(rename = "vault_change_not_confirmed")]
    VaultChangeNotConfirmed,
    #[serde(rename = "vault_change_not_confirmed_audit_unavailable")]
    VaultChangeNotConfirmedAuditUnavailable,
    #[serde(rename = "vault_changed_audit_unavailable")]
    VaultChangedAuditUnavailable,
    #[serde(rename = "vault_device_key_missing")]
    VaultDeviceKeyMissing,
    #[serde(rename = "vault_device_key_unavailable")]
    VaultDeviceKeyUnavailable,
    #[serde(rename = "vault_recovery_code_needed")]
    VaultRecoveryCodeNeeded,
    #[serde(rename = "vault_recovery_code_invalid")]
    VaultRecoveryCodeInvalid,
    #[serde(rename = "vault_wrong_recovery_code")]
    VaultWrongRecoveryCode,
    #[serde(rename = "vault_recovery_code_not_confirmed")]
    VaultRecoveryCodeNotConfirmed,
    #[serde(rename = "vault_password_change_needed")]
    VaultPasswordChangeNeeded,
}
impl VaultErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultForbidden => "vault_forbidden",
            Self::VaultLocked => "vault_locked",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::VaultBusy => "vault_busy",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultCapacity => "vault_capacity",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultMigrationUnavailable => "vault_migration_unavailable",
            Self::VaultChangeUnchanged => "vault_change_unchanged",
            Self::VaultChangeUnchangedAuditUnavailable => {
                "vault_change_unchanged_audit_unavailable"
            }
            Self::VaultChangeNotConfirmed => "vault_change_not_confirmed",
            Self::VaultChangeNotConfirmedAuditUnavailable => {
                "vault_change_not_confirmed_audit_unavailable"
            }
            Self::VaultChangedAuditUnavailable => "vault_changed_audit_unavailable",
            Self::VaultDeviceKeyMissing => "vault_device_key_missing",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
            Self::VaultRecoveryCodeNotConfirmed => "vault_recovery_code_not_confirmed",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatSaveParams {
    pub token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BoatErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "boat_not_configured")]
    BoatNotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "boat_storage_unavailable")]
    BoatStorageUnavailable,
    #[serde(rename = "boat_resource_missing")]
    BoatResourceMissing,
    #[serde(rename = "boat_unreachable")]
    BoatUnreachable,
    #[serde(rename = "boat_worker_unavailable")]
    BoatWorkerUnavailable,
    #[serde(rename = "boat_environment_blocks_credentials")]
    BoatEnvironmentBlocksCredentials,
    #[serde(rename = "boat_provisioning_uncertain")]
    BoatProvisioningUncertain,
    #[serde(rename = "boat_cleanup_uncertain")]
    BoatCleanupUncertain,
    #[serde(rename = "boat_sign_in_unavailable")]
    BoatSignInUnavailable,
}
impl BoatErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::BoatNotConfigured => "boat_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatUnreachable => "boat_unreachable",
            Self::BoatWorkerUnavailable => "boat_worker_unavailable",
            Self::BoatEnvironmentBlocksCredentials => "boat_environment_blocks_credentials",
            Self::BoatProvisioningUncertain => "boat_provisioning_uncertain",
            Self::BoatCleanupUncertain => "boat_cleanup_uncertain",
            Self::BoatSignInUnavailable => "boat_sign_in_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<BoatSignInState>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatSignInState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent37SaveParams {
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Agent37ErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "agent37_not_configured")]
    Agent37NotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "agent37_storage_unavailable")]
    Agent37StorageUnavailable,
    #[serde(rename = "agent37_resource_missing")]
    Agent37ResourceMissing,
    #[serde(rename = "agent37_unreachable")]
    Agent37Unreachable,
    #[serde(rename = "agent37_unavailable")]
    Agent37Unavailable,
    #[serde(rename = "agent37_provisioning_uncertain")]
    Agent37ProvisioningUncertain,
    #[serde(rename = "agent37_cleanup_uncertain")]
    Agent37CleanupUncertain,
}
impl Agent37ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConfigured => "agent37_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::Agent37StorageUnavailable => "agent37_storage_unavailable",
            Self::Agent37ResourceMissing => "agent37_resource_missing",
            Self::Agent37Unreachable => "agent37_unreachable",
            Self::Agent37Unavailable => "agent37_unavailable",
            Self::Agent37ProvisioningUncertain => "agent37_provisioning_uncertain",
            Self::Agent37CleanupUncertain => "agent37_cleanup_uncertain",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent37Status {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Cloud {
    #[serde(rename = "boat")]
    Boat,
    #[serde(rename = "agent37")]
    Agent37,
}
impl Cloud {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Agent37 => "agent37",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudChooseParams {
    pub cloud: Cloud,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "cloud_not_configured")]
    CloudNotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "cloud_storage_unavailable")]
    CloudStorageUnavailable,
}
impl CloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::CloudStorageUnavailable => "cloud_storage_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudChoice {
    pub cloud: Cloud,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "aws_setup_unavailable")]
    AwsSetupUnavailable,
    #[serde(rename = "aws_setup_not_open")]
    AwsSetupNotOpen,
    #[serde(rename = "aws_setup_moved_on")]
    AwsSetupMovedOn,
    #[serde(rename = "aws_profile_unknown")]
    AwsProfileUnknown,
    #[serde(rename = "aws_region_needed")]
    AwsRegionNeeded,
    #[serde(rename = "aws_denied")]
    AwsDenied,
    #[serde(rename = "aws_unavailable")]
    AwsUnavailable,
    #[serde(rename = "aws_stack_stuck")]
    AwsStackStuck,
    #[serde(rename = "aws_audit_unavailable")]
    AwsAuditUnavailable,
}
impl AwsSetupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AwsAuditUnavailable => "aws_audit_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsProfileKind {
    #[serde(rename = "keys")]
    Keys,
    #[serde(rename = "singleSignOn")]
    SingleSignOn,
    #[serde(rename = "assumedRole")]
    AssumedRole,
    #[serde(rename = "process")]
    Process,
    #[serde(rename = "other")]
    Other,
}
impl AwsProfileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keys => "keys",
            Self::SingleSignOn => "singleSignOn",
            Self::AssumedRole => "assumedRole",
            Self::Process => "process",
            Self::Other => "other",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsProfile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    pub kind: AwsProfileKind,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsProfilesResult {
    pub profiles: Vec<AwsProfile>,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupStep {
    #[serde(rename = "looking")]
    Looking,
    #[serde(rename = "foreign")]
    Foreign,
    #[serde(rename = "offering")]
    Offering,
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "shown")]
    Shown,
    #[serde(rename = "executing")]
    Executing,
    #[serde(rename = "following")]
    Following,
    #[serde(rename = "protecting")]
    Protecting,
    #[serde(rename = "verifying")]
    Verifying,
    #[serde(rename = "removable")]
    Removable,
    #[serde(rename = "removing")]
    Removing,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "undone")]
    Undone,
    #[serde(rename = "notServing")]
    NotServing,
}
impl AwsSetupStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Looking => "looking",
            Self::Foreign => "foreign",
            Self::Offering => "offering",
            Self::Planning => "planning",
            Self::Shown => "shown",
            Self::Executing => "executing",
            Self::Following => "following",
            Self::Protecting => "protecting",
            Self::Verifying => "verifying",
            Self::Removable => "removable",
            Self::Removing => "removing",
            Self::Ready => "ready",
            Self::Undone => "undone",
            Self::NotServing => "notServing",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupOffer {
    #[serde(rename = "create")]
    Create,
    #[serde(rename = "update")]
    Update,
}
impl AwsSetupOffer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsChangeAction {
    #[serde(rename = "add")]
    Add,
    #[serde(rename = "modify")]
    Modify,
    #[serde(rename = "remove")]
    Remove,
}
impl AwsChangeAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Modify => "modify",
            Self::Remove => "remove",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsChange {
    pub action: AwsChangeAction,
    pub logical_id: String,
    pub kind: String,
    pub replaces: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupTrouble {
    pub code: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupView {
    pub setup: u64,
    pub run: u64,
    pub profile: String,
    pub region: String,
    pub release: String,
    pub step: AwsSetupStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<AwsSetupOffer>,
    pub changes: Vec<AwsChange>,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<AwsSetupTrouble>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupResult {
    pub setup: AwsSetupView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<AwsSetupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupBeginParams {
    pub profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupForm {
    pub gateway_address: String,
    pub admin_email: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupPlanParams {
    pub setup: u64,
    pub run: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<AwsSetupForm>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupPressParams {
    pub setup: u64,
    pub run: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupCloseParams {
    pub setup: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGatewayParams {
    pub setup: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGatewayResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_at: Option<String>,
    pub recorded: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxState {
    #[serde(rename = "provisioning")]
    Provisioning,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "sleeping")]
    Sleeping,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "deleted")]
    Deleted,
}
impl CloudBoxState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provisioning => "provisioning",
            Self::Running => "running",
            Self::Sleeping => "sleeping",
            Self::Refused => "refused",
            Self::Deleted => "deleted",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxSummary {
    pub box_id: String,
    pub name: String,
    pub cloud: Cloud,
    pub vm: String,
    pub url: String,
    pub state: CloudBoxState,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxCreateParams {
    pub box_id: String,
    pub name: String,
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxEnsureParams {
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxIdParams {
    pub box_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxRenameParams {
    pub box_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxesListResult {
    pub complete: bool,
    pub boxes: Vec<CloudBoxSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxCreateResult {
    pub cloud_box: CloudBoxSummary,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxWakeResult {
    pub box_id: String,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxResult {
    pub cloud_box: CloudBoxSummary,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxDeleteResult {
    pub box_id: String,
    pub deleted: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "cloud_not_configured")]
    CloudNotConfigured,
    #[serde(rename = "cloud_box_not_found")]
    CloudBoxNotFound,
    #[serde(rename = "cloud_box_already_exists")]
    CloudBoxAlreadyExists,
    #[serde(rename = "cloud_box_not_active")]
    CloudBoxNotActive,
    #[serde(rename = "cloud_box_active_work")]
    CloudBoxActiveWork,
    #[serde(rename = "cloud_box_in_use")]
    CloudBoxInUse,
    #[serde(rename = "cloud_box_stopping")]
    CloudBoxStopping,
    #[serde(rename = "cloud_box_admission_refused")]
    CloudBoxAdmissionRefused,
    #[serde(rename = "cloud_box_bootstrap_failed")]
    CloudBoxBootstrapFailed,
    #[serde(rename = "cloud_box_provider_failed")]
    CloudBoxProviderFailed,
    #[serde(rename = "cloud_box_storage_unavailable")]
    CloudBoxStorageUnavailable,
}
impl CloudBoxErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxAlreadyExists => "cloud_box_already_exists",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxActiveWork => "cloud_box_active_work",
            Self::CloudBoxInUse => "cloud_box_in_use",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxAdmissionRefused => "cloud_box_admission_refused",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
            Self::CloudBoxProviderFailed => "cloud_box_provider_failed",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VmLifetimeMode {
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "after")]
    After,
}
impl VmLifetimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::After => "after",
        }
    }
}
pub type VmLifetimeSeconds = u64;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BoatRuntimeSelection {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "after")]
    After,
}
impl BoatRuntimeSelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Never => "never",
            Self::After => "after",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookCursorParams {
    pub conversation_id: String,
    pub credential_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_source_head: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookResetParams {
    pub conversation_id: String,
    pub credential_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookCursorResult {
    pub scope: RecordScope,
    pub position: String,
    pub reset_required: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_source_head: Option<ConversationRecordsHeadResult>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookResetResult {
    pub request_id: String,
    pub receipt_id: String,
    pub scope: RecordScope,
    pub position: String,
    pub applied_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceStatus {
    pub key_saved: bool,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSaveKeyParams {
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceCallPlace {
    #[serde(rename = "decisions")]
    Decisions,
}
impl VoiceCallPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decisions => "decisions",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceStartCallParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<VoiceCallPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallLeaseParams {
    pub grant_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallLeaseResult {
    pub expires_at: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceTransport {
    #[serde(rename = "webrtc")]
    Webrtc,
    #[serde(rename = "scripted")]
    Scripted,
}
impl VoiceTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webrtc => "webrtc",
            Self::Scripted => "scripted",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceToolName {
    #[serde(rename = "send_to_agent")]
    SendToAgent,
    #[serde(rename = "stop_agent")]
    StopAgent,
    #[serde(rename = "read_chat")]
    ReadChat,
    #[serde(rename = "list_changes")]
    ListChanges,
    #[serde(rename = "read_change")]
    ReadChange,
    #[serde(rename = "list_files")]
    ListFiles,
    #[serde(rename = "read_file")]
    ReadFile,
    #[serde(rename = "search_files")]
    SearchFiles,
    #[serde(rename = "open_decision")]
    OpenDecision,
    #[serde(rename = "pick_choice")]
    PickChoice,
    #[serde(rename = "decide")]
    Decide,
    #[serde(rename = "undo")]
    Undo,
    #[serde(rename = "later")]
    Later,
    #[serde(rename = "rethink")]
    Rethink,
}
impl VoiceToolName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SendToAgent => "send_to_agent",
            Self::StopAgent => "stop_agent",
            Self::ReadChat => "read_chat",
            Self::ListChanges => "list_changes",
            Self::ReadChange => "read_change",
            Self::ListFiles => "list_files",
            Self::ReadFile => "read_file",
            Self::SearchFiles => "search_files",
            Self::OpenDecision => "open_decision",
            Self::PickChoice => "pick_choice",
            Self::Decide => "decide",
            Self::Undo => "undo",
            Self::Later => "later",
            Self::Rethink => "rethink",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceReadTool {
    #[serde(rename = "read_chat")]
    ReadChat,
    #[serde(rename = "list_changes")]
    ListChanges,
    #[serde(rename = "read_change")]
    ReadChange,
    #[serde(rename = "list_files")]
    ListFiles,
    #[serde(rename = "read_file")]
    ReadFile,
    #[serde(rename = "search_files")]
    SearchFiles,
}
impl VoiceReadTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadChat => "read_chat",
            Self::ListChanges => "list_changes",
            Self::ReadChange => "read_change",
            Self::ListFiles => "list_files",
            Self::ReadFile => "read_file",
            Self::SearchFiles => "search_files",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadArguments {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadParams {
    pub grant_id: String,
    pub ask_id: String,
    pub tool: VoiceReadTool,
    pub arguments: VoiceReadArguments,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadResult {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCall {
    pub transport: VoiceTransport,
    pub call_url: String,
    pub client_secret: String,
    pub expires_at: u64,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_expires_at: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceErrorCode {
    #[serde(rename = "voice_not_configured")]
    VoiceNotConfigured,
    #[serde(rename = "voice_key_missing")]
    VoiceKeyMissing,
    #[serde(rename = "voice_key_rejected")]
    VoiceKeyRejected,
    #[serde(rename = "voice_unreachable")]
    VoiceUnreachable,
    #[serde(rename = "voice_storage_unavailable")]
    VoiceStorageUnavailable,
    #[serde(rename = "voice_audit_unavailable")]
    VoiceAuditUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "decision_not_waiting")]
    DecisionNotWaiting,
    #[serde(rename = "voice_grant_unknown")]
    VoiceGrantUnknown,
}
impl VoiceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleRole {
    #[serde(rename = "coordinator")]
    Coordinator,
    #[serde(rename = "thread")]
    Thread,
}
impl ReplyStyleRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coordinator => "coordinator",
            Self::Thread => "thread",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleMode {
    #[serde(rename = "plain")]
    Plain,
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "custom")]
    Custom,
}
impl ReplyStyleMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Off => "off",
            Self::Custom => "custom",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleChoice {
    pub mode: ReplyStyleMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleRoles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<ReplyStyleChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ReplyStyleChoice>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleReadParams {
    #[serde(
        default,
        deserialize_with = "super::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub channel_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleSelection {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "plain")]
    Plain,
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "custom")]
    Custom,
}
impl ReplyStyleSelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Plain => "plain",
            Self::Off => "off",
            Self::Custom => "custom",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleSetParams {
    #[serde(
        default,
        deserialize_with = "super::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub channel_id: Option<String>,
    pub role: ReplyStyleRole,
    pub mode: ReplyStyleSelection,
    #[serde(
        default,
        deserialize_with = "super::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    pub nessa: ReplyStyleRoles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ReplyStyleRoles>,
    pub effective: ReplyStyleEffective,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleEffective {
    pub coordinator: ReplyStyleChoice,
    pub thread: ReplyStyleChoice,
}
pub type TerminalId = String;
pub type TerminalViewId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalOpenParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub cols: u64,
    pub rows: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalSummary {
    pub terminal_id: TerminalId,
    pub title: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub folder: String,
    pub shell: String,
    pub runs_on: String,
    pub started_at_ms: u64,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_status: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program_status: Option<TerminalProgramStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalProgramStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
    pub updated_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalOpenResult {
    pub terminal: TerminalSummary,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalListResult {
    pub terminals: Vec<TerminalSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalListed {
    pub terminals: Vec<TerminalSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalViewParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub cols: u64,
    pub rows: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalDetachParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalInputParams {
    pub terminal_id: TerminalId,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalHistoryParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub start: u64,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalReadParams {
    pub terminal_id: TerminalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u64>,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalReadResult {
    pub start: u64,
    pub lines: Vec<String>,
    pub total: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalCloseParams {
    pub terminal_id: TerminalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalRenameParams {
    pub terminal_id: TerminalId,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeRule {
    pub program: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub action: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeSettings {
    pub enabled: bool,
    pub rules: Vec<TerminalResumeRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalSavedProgram {
    pub terminal_id: TerminalId,
    pub title: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub saved_at_ms: u64,
    pub comes_back: bool,
    pub open: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TerminalErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "terminal_unavailable")]
    TerminalUnavailable,
    #[serde(rename = "channel_not_found")]
    ChannelNotFound,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "terminal_folder_missing")]
    TerminalFolderMissing,
    #[serde(rename = "terminal_limit")]
    TerminalLimit,
    #[serde(rename = "terminal_start_failed")]
    TerminalStartFailed,
    #[serde(rename = "terminal_not_found")]
    TerminalNotFound,
    #[serde(rename = "terminal_closing")]
    TerminalClosing,
    #[serde(rename = "terminal_resume_storage_unavailable")]
    TerminalResumeStorageUnavailable,
    #[serde(rename = "terminal_resume_rules_limit")]
    TerminalResumeRulesLimit,
    #[serde(rename = "terminal_resume_rule_invalid")]
    TerminalResumeRuleInvalid,
}
impl TerminalErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::ChannelNotFound => "channel_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::TerminalFolderMissing => "terminal_folder_missing",
            Self::TerminalLimit => "terminal_limit",
            Self::TerminalStartFailed => "terminal_start_failed",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalClosing => "terminal_closing",
            Self::TerminalResumeStorageUnavailable => "terminal_resume_storage_unavailable",
            Self::TerminalResumeRulesLimit => "terminal_resume_rules_limit",
            Self::TerminalResumeRuleInvalid => "terminal_resume_rule_invalid",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeState {
    pub settings: TerminalResumeSettings,
    pub saved: Vec<TerminalSavedProgram>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalForgetSavedParams {
    pub terminal_id: TerminalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalOutput {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub message: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueStatus {
    #[serde(rename = "backlog")]
    Backlog,
    #[serde(rename = "todo")]
    Todo,
    #[serde(rename = "working")]
    Working,
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "canceled")]
    Canceled,
}
impl IssueStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::Working => "working",
            Self::Review => "review",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssuePriority {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "urgent")]
    Urgent,
    #[serde(rename = "high")]
    High,
    #[serde(rename = "medium")]
    Medium,
    #[serde(rename = "low")]
    Low,
}
impl IssuePriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueIntent {
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "plan")]
    Plan,
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "question")]
    Question,
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "done")]
    Done,
}
impl IssueIntent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Plan => "plan",
            Self::Update => "update",
            Self::Question => "question",
            Self::Review => "review",
            Self::Done => "done",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueActor {
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueExternal {
    pub source: String,
    pub reference: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueAssignment {
    pub thread_id: String,
    pub started_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Issue {
    pub issue_id: String,
    pub number: u64,
    pub project_id: String,
    pub title: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_source_bytes: Option<u64>,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_of: Option<IssueExternal>,
    pub created_by: IssueActor,
    pub created_at: u64,
    pub updated_at: u64,
    pub version: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub entry_count: u64,
    pub last_entry_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEvent {
    pub change: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_number: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<IssueOpenedValues>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueDecision {
    pub thread_id: String,
    pub decision_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntry {
    pub entry_id: String,
    pub at: u64,
    pub author: IssueActor,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<IssueIntent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<IssueDecision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<IssueEvent>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "issue_not_found")]
    IssueNotFound,
    #[serde(rename = "issue_stale")]
    IssueStale,
    #[serde(rename = "issue_closed")]
    IssueClosed,
    #[serde(rename = "issue_status_move")]
    IssueStatusMove,
    #[serde(rename = "issue_already_there")]
    IssueAlreadyThere,
    #[serde(rename = "issue_not_there")]
    IssueNotThere,
    #[serde(rename = "issue_unchanged")]
    IssueUnchanged,
    #[serde(rename = "issue_own_parent")]
    IssueOwnParent,
    #[serde(rename = "issue_too_many_links")]
    IssueTooManyLinks,
    #[serde(rename = "issue_thread_not_found")]
    IssueThreadNotFound,
    #[serde(rename = "issue_project_external")]
    IssueProjectExternal,
    #[serde(rename = "issue_project_not_external")]
    IssueProjectNotExternal,
    #[serde(rename = "issue_source_not_connected")]
    IssueSourceNotConnected,
    #[serde(rename = "issue_source_not_found")]
    IssueSourceNotFound,
    #[serde(rename = "issue_source_unauthorized")]
    IssueSourceUnauthorized,
    #[serde(rename = "issue_source_unreachable")]
    IssueSourceUnreachable,
    #[serde(rename = "issue_not_permitted")]
    IssueNotPermitted,
    #[serde(rename = "issues_unavailable")]
    IssuesUnavailable,
    #[serde(rename = "issue_parent_cycle")]
    IssueParentCycle,
    #[serde(rename = "issue_parent_too_deep")]
    IssueParentTooDeep,
    #[serde(rename = "issue_parent_other_project")]
    IssueParentOtherProject,
    #[serde(rename = "issue_too_many_helpers")]
    IssueTooManyHelpers,
    #[serde(rename = "issue_mirror_field")]
    IssueMirrorField,
    #[serde(rename = "issue_source_stale")]
    IssueSourceStale,
    #[serde(rename = "issue_source_changed")]
    IssueSourceChanged,
    #[serde(rename = "issue_link_taken")]
    IssueLinkTaken,
    #[serde(rename = "issue_link_from_source")]
    IssueLinkFromSource,
    #[serde(rename = "issue_source_pending")]
    IssueSourcePending,
    #[serde(rename = "issue_source_rate_limited")]
    IssueSourceRateLimited,
    #[serde(rename = "issue_thread_not_started")]
    IssueThreadNotStarted,
    #[serde(rename = "issue_slot_closed")]
    IssueSlotClosed,
    #[serde(rename = "issue_slot_capacity")]
    IssueSlotCapacity,
}
impl IssueErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::IssueNotFound => "issue_not_found",
            Self::IssueStale => "issue_stale",
            Self::IssueClosed => "issue_closed",
            Self::IssueStatusMove => "issue_status_move",
            Self::IssueAlreadyThere => "issue_already_there",
            Self::IssueNotThere => "issue_not_there",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueTooManyLinks => "issue_too_many_links",
            Self::IssueThreadNotFound => "issue_thread_not_found",
            Self::IssueProjectExternal => "issue_project_external",
            Self::IssueProjectNotExternal => "issue_project_not_external",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueTooManyHelpers => "issue_too_many_helpers",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueSourceStale => "issue_source_stale",
            Self::IssueSourceChanged => "issue_source_changed",
            Self::IssueLinkTaken => "issue_link_taken",
            Self::IssueLinkFromSource => "issue_link_from_source",
            Self::IssueSourcePending => "issue_source_pending",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
            Self::IssueThreadNotStarted => "issue_thread_not_started",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotCapacity => "issue_slot_capacity",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCreateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<IssuePriority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<Vec<IssueExternal>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCreateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_reviews_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_discussion_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_source_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<IssueStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_closed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<IssueCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderReviewLifecycle {
    #[serde(rename = "draft")]
    Draft,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "closed")]
    Closed,
    #[serde(rename = "merged")]
    Merged,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl ProviderReviewLifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Merged => "merged",
            Self::Unavailable => "unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderReviewSide {
    #[serde(rename = "before")]
    Before,
    #[serde(rename = "after")]
    After,
}
impl ProviderReviewSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}
pub type ProviderReviewLine = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderIssueDiscussion {
    pub body: String,
    pub comments: Vec<ProviderIssueComment>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderIssueComment {
    pub author: String,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewDiscussion {
    pub side: ProviderReviewSide,
    pub line: ProviderReviewLine,
    pub resolved: bool,
    pub comments: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewFile {
    pub origin_number: u64,
    pub uploaded: bool,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    pub discussions: Vec<ProviderReviewDiscussion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewRevision {
    pub files: Vec<ProviderReviewFile>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewSummary {
    pub title: String,
    pub lifecycle: ProviderReviewLifecycle,
    pub revision_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisions: Option<Vec<ProviderReviewRevision>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderBoardCard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviews: Option<Vec<ProviderReviewSummary>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discussion: Option<ProviderIssueDiscussion>,
    pub issue_id: String,
    pub title: String,
    pub status: IssueStatus,
    pub native: String,
    pub labels: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderBoard {
    pub source_version: u64,
    pub more: bool,
    pub issues: Vec<ProviderBoardCard>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueListResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_board: Option<ProviderBoard>,
    pub issues: Vec<IssueCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<IssueCursor>,
    pub head: IssueCursor,
    pub more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restarted: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadResult {
    pub issue: Issue,
    pub entries: Vec<IssueEntry>,
    pub more_entries: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueUpdateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<IssuePriority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueUpdateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetStatusParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub action: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetStatusResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueHandOffParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueHandOffResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetHelperParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub thread_id: String,
    pub helping: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetHelperResult {
    pub issue: Issue,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueSlotName {
    #[serde(rename = "issue.details")]
    IssueDetails,
}
impl IssueSlotName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IssueDetails => "issue.details",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub slot: IssueSlotName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotResult {
    pub issue_version: u64,
    pub source_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<IssueSlotPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<AppTransfer>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotPage {
    pub uri: String,
    pub html: String,
    pub input_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_border: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotCallParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub page: String,
    pub call: IssueSlotCall,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotCloseParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub page: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotCall {
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<IssueSlotReactionTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotReactionTarget {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotCallResult {
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCommentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<IssueIntent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCommentResult {
    pub entry_id: String,
    pub issue_id: String,
    pub at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueLinkExternalParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub external: IssueExternal,
    pub linked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueLinkExternalResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSource {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceView {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_id: Option<u64>,
    pub state: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSyncStatus {
    pub state: String,
    pub source_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadSourceParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetSourceParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
    pub source: IssueSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_version: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_provider: Option<String>,
    pub project_id: String,
    pub source: IssueSourceView,
    pub sync: IssueSyncStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSyncParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_source_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSyncResult {
    pub status: IssueSyncStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCursor {
    pub incarnation: String,
    pub change_seq: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCard {
    pub issue_id: String,
    pub number: u64,
    pub project_id: String,
    pub title: String,
    pub description_bytes: u64,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_of: Option<IssueExternal>,
    pub created_by: IssueActor,
    pub created_at: u64,
    pub updated_at: u64,
    pub version: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub helper_count: u64,
    pub entry_count: u64,
    pub last_entry_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueOpenedValues {
    pub title: String,
    pub description: String,
    pub description_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_cut: Option<bool>,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_thread_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntryAck {
    pub entry_id: String,
    pub issue_id: String,
    pub at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadTextParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadTextResult {
    pub text: String,
    pub bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueFollowParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_since: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueFollowed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<IssueSourceState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_unreadable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<IssueCounts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<IssueGithubReads>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_provider: Option<String>,
    pub project_id: String,
    pub source: IssueSourceView,
    pub sync: IssueSyncStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubReads {
    pub reads: Vec<IssueGithubMark>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubMark {
    pub issue_id: String,
    pub mark: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueChildrenCursor {
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueChildrenParams {
    pub issue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<IssueChildrenCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueChildrenResult {
    pub issues: Vec<IssueCard>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<IssueChildrenCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProjectCount {
    pub project_id: String,
    pub open: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCounts {
    pub projects: Vec<IssueProjectCount>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueGithubRefresh {
    #[serde(rename = "cached")]
    Cached,
    #[serde(rename = "now")]
    Now,
}
impl IssueGithubRefresh {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cached => "cached",
            Self::Now => "now",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadGithubParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub refresh: IssueGithubRefresh,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubCheck {
    pub name: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubPull {
    pub reference: String,
    pub title: String,
    pub state: String,
    pub roll: String,
    pub commits: u64,
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<bool>,
    pub reviewers: Vec<String>,
    pub review: String,
    pub checks: Vec<IssueGithubCheck>,
    pub checks_truncated: bool,
    pub checking: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubIssue {
    pub reference: String,
    pub title: String,
    pub closed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadGithubResult {
    pub issue_id: String,
    pub read_at: u64,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<u64>,
    pub pull_requests: Vec<IssueGithubPull>,
    pub issues: Vec<IssueGithubIssue>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueStartLead {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewOpenParams {
    pub conversation_id: String,
    pub port: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmptyResult {}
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
pub struct RemoteGateway {
    pub id: String,
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub local_port: u64,
    pub added_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteListResult {
    pub items: Vec<RemoteGateway>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteAddParams {
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteIdParams {
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteCredentialResult {
    pub id: String,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRefreshParams {
    pub identity_token: String,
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
pub struct BudgetChangeResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BudgetErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "budget_subject_not_found")]
    BudgetSubjectNotFound,
    #[serde(rename = "budget_capacity")]
    BudgetCapacity,
    #[serde(rename = "budget_store_unavailable")]
    BudgetStoreUnavailable,
    #[serde(rename = "usage_window_too_long")]
    UsageWindowTooLong,
}
impl BudgetErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetCapacity => "budget_capacity",
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
            Self::UsageWindowTooLong => "usage_window_too_long",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetLimitView {
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
    pub limit_micros: CostMicros,
    pub spent_micros: CostMicros,
    pub reserved_micros: CostMicros,
    pub period_end_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_at_ms: Option<u64>,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetListResult {
    pub revision: u64,
    pub limits: Vec<BudgetLimitView>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BudgetPeriod {
    #[serde(rename = "day")]
    Day,
    #[serde(rename = "month")]
    Month,
}
impl BudgetPeriod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Month => "month",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetRemoveParams {
    pub request_id: String,
    pub revision: u64,
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetScopeRef {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetSetParams {
    pub request_id: String,
    pub revision: u64,
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
    pub limit_micros: CostMicros,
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
    #[serde(rename = "connector_busy")]
    ConnectorBusy,
    #[serde(rename = "connector_capacity")]
    ConnectorCapacity,
    #[serde(rename = "connector_store_unavailable")]
    ConnectorStoreUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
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
            Self::ConnectorBusy => "connector_busy",
            Self::ConnectorCapacity => "connector_capacity",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
            Self::GithubAppNotRegistered => "github_app_not_registered",
            Self::GithubAppUnavailable => "github_app_unavailable",
            Self::GithubInstallationUnknown => "github_installation_unknown",
        }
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
pub struct ConversationBudgetExhausted {
    pub scope: String,
    pub period: BudgetPeriod,
    pub period_end_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationResetSandboxParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_lease: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationResetSandboxResult {
    pub request_id: String,
    pub sandbox: ConversationSandbox,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSandbox {
    pub state: String,
    pub generation: u64,
    pub since_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_budget_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetProfileParams {
    pub conversation_id: String,
    pub request_id: String,
    pub profile_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_unbound: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationTurnFacts {
    pub initiator_id: String,
    pub owning_group_id: String,
    pub payer_kind: String,
    pub payer_id: String,
    pub payer_fallback: bool,
    pub profile_id: String,
    pub profile_revision: u64,
}
pub type CostMicros = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountChangeResult {
    pub request_id: String,
    pub applied: bool,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountClearKeyParams {
    pub request_id: String,
    pub revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelAccountErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "group_not_found")]
    GroupNotFound,
    #[serde(rename = "model_key_rejected")]
    ModelKeyRejected,
    #[serde(rename = "model_provider_unanswered")]
    ModelProviderUnanswered,
    #[serde(rename = "model_account_store_unavailable")]
    ModelAccountStoreUnavailable,
}
impl ModelAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
            Self::ModelAccountStoreUnavailable => "model_account_store_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountParams {
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountSetKeyParams {
    pub request_id: String,
    pub revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
    pub api_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountView {
    pub group_id: String,
    pub revision: u64,
    pub keys: Vec<ModelProviderName>,
    pub falls_back_to_organization: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelProviderName {
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "openai")]
    Openai,
}
impl ModelProviderName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageListResult {
    pub rows: Vec<ModelUsageRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelUsageOutcome {
    #[serde(rename = "settled")]
    Settled,
    #[serde(rename = "forfeit")]
    Forfeit,
    #[serde(rename = "refused_budget")]
    RefusedBudget,
    #[serde(rename = "refused_key_removed")]
    RefusedKeyRemoved,
    #[serde(rename = "provider_refused")]
    ProviderRefused,
}
impl ModelUsageOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::Forfeit => "forfeit",
            Self::RefusedBudget => "refused_budget",
            Self::RefusedKeyRemoved => "refused_key_removed",
            Self::ProviderRefused => "provider_refused",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageRow {
    pub request_id: String,
    pub conversation_id: String,
    pub execution_id: String,
    pub run_epoch: u64,
    pub store_incarnation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_request_id: Option<String>,
    pub owning_group_id: String,
    pub initiator_id: String,
    pub origin_kind: String,
    pub payer_kind: String,
    pub payer_id: String,
    pub payer_fallback: bool,
    pub provider: ModelProviderName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ModelUsageTokens>,
    pub cost_micros: u64,
    pub reserved_micros: u64,
    pub price_version: String,
    pub outcome: ModelUsageOutcome,
    pub admitted_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageTokens {
    pub uncached_input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write5m: u64,
    pub cache_write30m: u64,
    pub cache_write1h: u64,
    pub cache_write12h: u64,
    pub unsplit_input: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsplit_ceiling: Option<String>,
    pub server_tool_uses: u64,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageRow {
    pub subject: BudgetScopeRef,
    pub cost_micros: CostMicros,
    pub requests: u64,
    pub turns: u64,
    pub chats_active: u64,
    pub chats_created: u64,
    pub issues_created: u64,
    pub issues_closed: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageSummaryParams {
    pub from: String,
    pub to: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageSummaryResult {
    pub from: String,
    pub to: String,
    pub as_of_ms: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub reconciled_through: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unattributed_micros: Option<CostMicros>,
    pub rows: Vec<UsageRow>,
    pub total: UsageRow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudTier {
    #[serde(rename = "free")]
    Free,
    #[serde(rename = "pro")]
    Pro,
    #[serde(rename = "max")]
    Max,
    #[serde(rename = "custom")]
    Custom,
}
impl NessaCloudTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Max => "max",
            Self::Custom => "custom",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
    #[serde(rename = "nessa_cloud_callback_unavailable")]
    NessaCloudCallbackUnavailable,
}
impl NessaCloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::NessaCloudCallbackUnavailable => "nessa_cloud_callback_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudAccount {
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudSignInCause {
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "rejected")]
    Rejected,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_unreachable")]
    NessaCloudUnreachable,
    #[serde(rename = "signed_out_by_nessa_cloud")]
    SignedOutByNessaCloud,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
}
impl NessaCloudSignInCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudUnreachable => "nessa_cloud_unreachable",
            Self::SignedOutByNessaCloud => "signed_out_by_nessa_cloud",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudSignInState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<NessaCloudSignInCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<NessaCloudAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<NessaCloudSignInState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<NessaCloudDirectoryState>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDirectoryState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHookProvider {
    #[serde(rename = "github")]
    Github,
    #[serde(rename = "github_app")]
    GithubApp,
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "stripe")]
    Stripe,
    #[serde(rename = "sentry")]
    Sentry,
    #[serde(rename = "custom")]
    Custom,
}
impl NessaCloudHookProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::GithubApp => "github_app",
            Self::Linear => "linear",
            Self::Stripe => "stripe",
            Self::Sentry => "sentry",
            Self::Custom => "custom",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHooksStreamState {
    #[serde(rename = "idle")]
    Idle,
    #[serde(rename = "connecting")]
    Connecting,
    #[serde(rename = "live")]
    Live,
    #[serde(rename = "reconnecting")]
    Reconnecting,
}
impl NessaCloudHooksStreamState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Live => "live",
            Self::Reconnecting => "reconnecting",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudDeadLetterReason {
    #[serde(rename = "given_up")]
    GivenUp,
    #[serde(rename = "unknown_hook")]
    UnknownHook,
    #[serde(rename = "cannot_be_opened")]
    CannotBeOpened,
    #[serde(rename = "unreadable")]
    Unreadable,
    #[serde(rename = "no_signing_secret")]
    NoSigningSecret,
    #[serde(rename = "missing_signature")]
    MissingSignature,
    #[serde(rename = "duplicate_signature")]
    DuplicateSignature,
    #[serde(rename = "invalid_signature")]
    InvalidSignature,
    #[serde(rename = "stale_timestamp")]
    StaleTimestamp,
    #[serde(rename = "budget_exceeded")]
    BudgetExceeded,
    #[serde(rename = "unauthorized_creator")]
    UnauthorizedCreator,
    #[serde(rename = "conversation_unavailable")]
    ConversationUnavailable,
    #[serde(rename = "turn_refused")]
    TurnRefused,
    #[serde(rename = "turn_unconfirmed")]
    TurnUnconfirmed,
    #[serde(rename = "event_id_reused")]
    EventIdReused,
}
impl NessaCloudDeadLetterReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GivenUp => "given_up",
            Self::UnknownHook => "unknown_hook",
            Self::CannotBeOpened => "cannot_be_opened",
            Self::Unreadable => "unreadable",
            Self::NoSigningSecret => "no_signing_secret",
            Self::MissingSignature => "missing_signature",
            Self::DuplicateSignature => "duplicate_signature",
            Self::InvalidSignature => "invalid_signature",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UnauthorizedCreator => "unauthorized_creator",
            Self::ConversationUnavailable => "conversation_unavailable",
            Self::TurnRefused => "turn_refused",
            Self::TurnUnconfirmed => "turn_unconfirmed",
            Self::EventIdReused => "event_id_reused",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHooksErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "hook_limit_reached")]
    HookLimitReached,
    #[serde(rename = "hook_not_found")]
    HookNotFound,
    #[serde(rename = "dead_letter_not_found")]
    DeadLetterNotFound,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "conversation_forbidden")]
    ConversationForbidden,
    #[serde(rename = "webhooks_paused")]
    WebhooksPaused,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
}
impl NessaCloudHooksErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
            Self::DeadLetterNotFound => "dead_letter_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationForbidden => "conversation_forbidden",
            Self::WebhooksPaused => "webhooks_paused",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookSummary {
    pub hook_id: String,
    pub label: String,
    pub provider: NessaCloudHookProvider,
    pub conversation_id: String,
    pub url: String,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_delivered_at: Option<u64>,
    pub delivered_count: u64,
    pub needs_signing_secret: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHooksListResult {
    pub state: String,
    pub stream_state: NessaCloudHooksStreamState,
    pub hooks: Vec<NessaCloudHookSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookCreateParams {
    pub label: String,
    pub provider: NessaCloudHookProvider,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookCreateResult {
    pub hook: NessaCloudHookSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_secret: Option<String>,
    pub signature_header: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookRevokeParams {
    pub hook_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookSetSigningSecretParams {
    pub hook_id: String,
    pub signing_secret: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDeadLetter {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<NessaCloudHookProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub count: u64,
    pub at: u64,
    pub reason: NessaCloudDeadLetterReason,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDeadLettersResult {
    pub items: Vec<NessaCloudDeadLetter>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDismissDeadLetterParams {
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationExpectedSelection {
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSwitchAgentResult {
    pub request_id: String,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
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
pub type ListCursor = String;
pub type ArtifactFolderId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LibraryErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "folder_not_found")]
    FolderNotFound,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "stale_change")]
    StaleChange,
    #[serde(rename = "folder_cycle")]
    FolderCycle,
    #[serde(rename = "different_owner")]
    DifferentOwner,
    #[serde(rename = "type_changed")]
    TypeChanged,
    #[serde(rename = "library_limit_reached")]
    LibraryLimitReached,
    #[serde(rename = "artifact_storage_full")]
    ArtifactStorageFull,
    #[serde(rename = "links_full")]
    LinksFull,
    #[serde(rename = "subscription_capacity")]
    SubscriptionCapacity,
    #[serde(rename = "subscription_duplicate")]
    SubscriptionDuplicate,
    #[serde(rename = "unknown_subscription")]
    UnknownSubscription,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "attachment_cleanup_unavailable")]
    AttachmentCleanupUnavailable,
    #[serde(rename = "library_storage_unavailable")]
    LibraryStorageUnavailable,
    #[serde(rename = "library_audit_unavailable")]
    LibraryAuditUnavailable,
}
impl LibraryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::StaleChange => "stale_change",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::TypeChanged => "type_changed",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::ArtifactStorageFull => "artifact_storage_full",
            Self::LinksFull => "links_full",
            Self::SubscriptionCapacity => "subscription_capacity",
            Self::SubscriptionDuplicate => "subscription_duplicate",
            Self::UnknownSubscription => "unknown_subscription",
            Self::RequestConflict => "request_conflict",
            Self::AttachmentCleanupUnavailable => "attachment_cleanup_unavailable",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
            Self::LibraryAuditUnavailable => "library_audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactPlace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<ArtifactFolderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactPlacement {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub name: String,
    pub place: ArtifactPlace,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCreateParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRenameParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub expected_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactMoveParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactDeleteParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryChangeResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChatsParams {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChat {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub made: bool,
    pub linked_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChatsResult {
    pub artifact_id: ArtifactId,
    pub chats: Vec<ArtifactChat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLinkParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFollowParams {
    pub follow_id: FollowId,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFollowed {
    pub version: ArtifactVersion,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFolder {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    pub reach: ArtifactReach,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderPlacement {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderListResult {
    pub folders: Vec<ArtifactFolder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCreateParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderRenameParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub expected_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderMoveParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderDeleteParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderChangeResult {
    pub request_id: String,
    pub folder: FolderPlacement,
}
pub type DocLiveId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "not_a_document")]
    NotADocument,
    #[serde(rename = "read_only")]
    ReadOnly,
    #[serde(rename = "missing_changes")]
    MissingChanges,
    #[serde(rename = "invalid_change")]
    InvalidChange,
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "live_full")]
    LiveFull,
    #[serde(rename = "live_ended")]
    LiveEnded,
    #[serde(rename = "version_cap")]
    VersionCap,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl DocErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::ReadOnly => "read_only",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocJoinParams {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub have: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocJoinResult {
    pub live_id: DocLiveId,
    pub writer_id: u64,
    pub can_write: bool,
    pub head: u64,
    pub parts: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocKeepParams {
    pub artifact_id: ArtifactId,
    pub numbers: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocKeepResult {
    pub can_write: bool,
    pub writers: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPersonKeyResult {
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPartParams {
    pub live_id: DocLiveId,
    pub part: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPartResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChangeParams {
    pub live_id: DocLiveId,
    pub data: String,
    pub piece: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChangeResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocPersonKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "invited")]
    Invited,
    #[serde(rename = "guest")]
    Guest,
}
impl DocPersonKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
            Self::Invited => "invited",
            Self::Guest => "guest",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPerson {
    pub kind: DocPersonKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPresenceParams {
    pub live_id: DocLiveId,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocDoneParams {
    pub live_id: DocLiveId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocDoneResult {
    pub version: ArtifactVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocLeaveParams {
    pub live_id: DocLiveId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChanged {
    pub live_id: DocLiveId,
    pub seq: u64,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
    pub by: DocPerson,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPresence {
    pub live_id: DocLiveId,
    pub writer_id: u64,
    pub by: DocPerson,
    pub here: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocEndReason {
    #[serde(rename = "access_ended")]
    AccessEnded,
    #[serde(rename = "removed")]
    Removed,
    #[serde(rename = "behind")]
    Behind,
    #[serde(rename = "reload")]
    Reload,
}
impl DocEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccessEnded => "access_ended",
            Self::Removed => "removed",
            Self::Behind => "behind",
            Self::Reload => "reload",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocEnded {
    pub live_id: DocLiveId,
    pub reason: DocEndReason,
}
pub type CloudPageId = String;
pub type CloudReleaseId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "username_needed")]
    UsernameNeeded,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "folder_not_found")]
    FolderNotFound,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "library_limit_reached")]
    LibraryLimitReached,
    #[serde(rename = "version_cap")]
    VersionCap,
    #[serde(rename = "unpublished_versions")]
    UnpublishedVersions,
    #[serde(rename = "page_not_found")]
    PageNotFound,
    #[serde(rename = "release_not_found")]
    ReleaseNotFound,
    #[serde(rename = "save_not_found")]
    SaveNotFound,
    #[serde(rename = "person_not_found")]
    PersonNotFound,
    #[serde(rename = "draft_not_found")]
    DraftNotFound,
    #[serde(rename = "stale_change")]
    StaleChange,
    #[serde(rename = "access_changed")]
    AccessChanged,
    #[serde(rename = "shared_content_stays")]
    SharedContentStays,
    #[serde(rename = "address_taken")]
    AddressTaken,
    #[serde(rename = "not_publishable")]
    NotPublishable,
    #[serde(rename = "copies_off")]
    CopiesOff,
    #[serde(rename = "page_too_large")]
    PageTooLarge,
    #[serde(rename = "page_limit_reached")]
    PageLimitReached,
    #[serde(rename = "publishing_paused")]
    PublishingPaused,
    #[serde(rename = "page_stopped")]
    PageStopped,
    #[serde(rename = "not_live")]
    NotLive,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "already_published")]
    AlreadyPublished,
    #[serde(rename = "already_invited")]
    AlreadyInvited,
    #[serde(rename = "not_confirmed")]
    NotConfirmed,
    #[serde(rename = "publish_unconfirmed")]
    PublishUnconfirmed,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "page_storage_unavailable")]
    PageStorageUnavailable,
    #[serde(rename = "page_audit_unavailable")]
    PageAuditUnavailable,
}
impl PageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::UsernameNeeded => "username_needed",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionCap => "version_cap",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::PageNotFound => "page_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::SaveNotFound => "save_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::DraftNotFound => "draft_not_found",
            Self::StaleChange => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::SharedContentStays => "shared_content_stays",
            Self::AddressTaken => "address_taken",
            Self::NotPublishable => "not_publishable",
            Self::CopiesOff => "copies_off",
            Self::PageTooLarge => "page_too_large",
            Self::PageLimitReached => "page_limit_reached",
            Self::PublishingPaused => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::NotLive => "not_live",
            Self::NotAllowed => "not_allowed",
            Self::AlreadyPublished => "already_published",
            Self::AlreadyInvited => "already_invited",
            Self::NotConfirmed => "not_confirmed",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::RequestConflict => "request_conflict",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAccess {
    #[serde(rename = "public")]
    Public,
    #[serde(rename = "link")]
    Link,
    #[serde(rename = "private")]
    Private,
}
impl PageAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Link => "link",
            Self::Private => "private",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageKind {
    #[serde(rename = "app")]
    App,
    #[serde(rename = "doc")]
    Doc,
}
impl PageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Doc => "doc",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageRole {
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "build")]
    Build,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageState {
    #[serde(rename = "unpublished")]
    Unpublished,
    #[serde(rename = "live")]
    Live,
    #[serde(rename = "down")]
    Down,
    #[serde(rename = "stopped")]
    Stopped,
}
impl PageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpublished => "unpublished",
            Self::Live => "live",
            Self::Down => "down",
            Self::Stopped => "stopped",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSummary {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    pub kind: PageKind,
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub state: PageState,
    pub access: PageAccess,
    pub role: PageRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<CloudReleaseId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<u64>,
    pub change: u64,
    pub seen: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageOptions {
    pub copies: bool,
    pub searchable: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAnyoneRole {
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageAnyoneRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAccessFixed {
    #[serde(rename = "shared_content")]
    SharedContent,
}
impl PageAccessFixed {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SharedContent => "shared_content",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageLive {
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    pub summary: PageSummary,
    pub options: PageOptions,
    pub live: PageLive,
    pub badge: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_unlock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_fixed: Option<PageAccessFixed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<PageDraft>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDraft {
    pub release: CloudReleaseId,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub at: u64,
    pub has_live: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageListResult {
    pub pages: Vec<PageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFindParams {
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFindResult {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReadParams {
    pub page_id: CloudPageId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageResult {
    pub page: Page,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChangeResult {
    pub request_id: String,
    pub page: Page,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChangedDetails {
    pub seen: u64,
    pub change: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<CloudReleaseId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<PagePersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFirst {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub access: PageAccess,
    pub options: PageOptions,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePublishParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<PageFirst>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<CloudPageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_change: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReleasesParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRelease {
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_live_at: Option<u64>,
    pub live: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReleasesResult {
    pub releases: Vec<PageRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_draft: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetAccessParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReplaceLinkParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetOptionsParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub options: PageOptions,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetLiveParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_live_change: u64,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetServerUnlockParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub on: bool,
    pub confirmed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageTakeDownParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDeleteParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDeleteResult {
    pub request_id: String,
    pub page_id: CloudPageId,
}
pub type PagePersonId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PagePersonState {
    #[serde(rename = "joined")]
    Joined,
    #[serde(rename = "invited")]
    Invited,
    #[serde(rename = "waiting_for_key")]
    WaitingForKey,
}
impl PagePersonState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Invited => "invited",
            Self::WaitingForKey => "waiting_for_key",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePerson {
    pub person_id: PagePersonId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    pub role: PageRole,
    pub state: PagePersonState,
    pub here: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_code: Option<String>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePeopleParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePeopleResult {
    pub people: Vec<PagePerson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageInviteRole {
    #[serde(rename = "build")]
    Build,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageInviteRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageInviteParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub email: String,
    pub role: PageInviteRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetRoleParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub person_id: PagePersonId,
    pub expected_person_change: u64,
    pub role: PageInviteRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRemovePersonParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub person_id: PagePersonId,
    pub expected_person_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePersonResult {
    pub request_id: String,
    pub person: PagePerson,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRemovePersonResult {
    pub request_id: String,
    pub person_id: PagePersonId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCopyParams {
    pub request_id: String,
    pub url: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCheckOutParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<ArtifactVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageArtifactResult {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub release: CloudReleaseId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStandingParams {
    pub page_id: CloudPageId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageLiveRelease {
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<PagePersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStandingResult {
    pub page_id: CloudPageId,
    pub seen: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newest: Option<ArtifactVersion>,
    pub has_live: bool,
    pub published: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merging: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<PageLiveRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<PagePersonId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePublishDraftParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<CloudReleaseId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCloseDraftParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub release: CloudReleaseId,
}
pub type PageSaveId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSavesParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSave {
    pub save_id: PageSaveId,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSavesResult {
    pub saves: Vec<PageSave>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreSaveParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub save_id: PageSaveId,
    pub expected_live_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreSaveResult {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced: Option<PageSave>,
    pub page: Page,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitsParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitDay {
    pub day: String,
    pub visits: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitsResult {
    pub days: Vec<PageVisitDay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CopiesErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "computer_not_found")]
    ComputerNotFound,
    #[serde(rename = "copy_not_found")]
    CopyNotFound,
    #[serde(rename = "not_copyable")]
    NotCopyable,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "copy_unreadable")]
    CopyUnreadable,
    #[serde(rename = "copies_storage_unavailable")]
    CopiesStorageUnavailable,
    #[serde(rename = "copies_audit_unavailable")]
    CopiesAuditUnavailable,
}
impl CopiesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopyNotFound => "copy_not_found",
            Self::NotCopyable => "not_copyable",
            Self::RequestConflict => "request_conflict",
            Self::CopyUnreadable => "copy_unreadable",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
            Self::CopiesAuditUnavailable => "copies_audit_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CopiesState {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "copying")]
    Copying,
    #[serde(rename = "up_to_date")]
    UpToDate,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "full")]
    Full,
    #[serde(rename = "stopping")]
    Stopping,
}
impl CopiesState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Copying => "copying",
            Self::UpToDate => "up_to_date",
            Self::Waiting => "waiting",
            Self::Full => "full",
            Self::Stopping => "stopping",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesStatus {
    pub state: CopiesState,
    pub waiting: u64,
    pub copied: u64,
    pub only_here: u64,
    pub failed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_copied_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesSetParams {
    pub request_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesSetArtifactParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub copy: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesChangeResult {
    pub request_id: String,
    pub status: CopiesStatus,
}
pub type CloudDeviceId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyComputer {
    pub computer_id: CloudDeviceId,
    pub name: String,
    pub copies: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_copied_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesComputersParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesComputersResult {
    pub computers: Vec<CopyComputer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyRow {
    pub artifact_id: ArtifactId,
    pub name: String,
    pub mime_type: String,
    pub kind: ArtifactKind,
    pub size: u64,
    pub version: ArtifactVersion,
    pub recorded_at: u64,
    pub copied_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesListParams {
    pub computer_id: CloudDeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesListResult {
    pub copies: Vec<CopyRow>,
    pub unreadable: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactCopyState {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "only_here")]
    OnlyHere,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "copied")]
    Copied,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "not_copyable")]
    NotCopyable,
}
impl ArtifactCopyState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OnlyHere => "only_here",
            Self::Waiting => "waiting",
            Self::Copied => "copied",
            Self::Failed => "failed",
            Self::NotCopyable => "not_copyable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCopy {
    pub artifact_id: ArtifactId,
    pub state: ArtifactCopyState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesFindParams {
    pub artifact_ids: Vec<ArtifactId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesFindResult {
    pub copies: Vec<ArtifactCopy>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesReadResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesReadParams {
    pub computer_id: CloudDeviceId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub offset: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountKeyErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_exists")]
    AccountKeyExists,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "account_key_replaced")]
    AccountKeyReplaced,
    #[serde(rename = "approval_not_found")]
    ApprovalNotFound,
    #[serde(rename = "approval_number_wrong")]
    ApprovalNumberWrong,
    #[serde(rename = "recovery_code_missing")]
    RecoveryCodeMissing,
    #[serde(rename = "recovery_code_needed")]
    RecoveryCodeNeeded,
    #[serde(rename = "recovery_code_wrong")]
    RecoveryCodeWrong,
    #[serde(rename = "device_not_found")]
    DeviceNotFound,
    #[serde(rename = "last_device")]
    LastDevice,
    #[serde(rename = "not_confirmed")]
    NotConfirmed,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "account_key_storage_unavailable")]
    AccountKeyStorageUnavailable,
    #[serde(rename = "account_key_audit_unavailable")]
    AccountKeyAuditUnavailable,
}
impl AccountKeyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
            Self::DeviceNotFound => "device_not_found",
            Self::LastDevice => "last_device",
            Self::NotConfirmed => "not_confirmed",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountKeyState {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "changing")]
    Changing,
    #[serde(rename = "replaced")]
    Replaced,
}
impl AccountKeyState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Missing => "missing",
            Self::Waiting => "waiting",
            Self::Ready => "ready",
            Self::Changing => "changing",
            Self::Replaced => "replaced",
        }
    }
}
pub type AccountApprovalId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRequest {
    pub approval_id: AccountApprovalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    pub confirmed: bool,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyStatus {
    pub state: AccountKeyState,
    pub server_access: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<AccountKeyRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_code_waiting: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRequestParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyChangeResult {
    pub request_id: String,
    pub status: AccountKeyStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRecoverParams {
    pub request_id: String,
    pub recovery_code: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountDeviceKind {
    #[serde(rename = "computer")]
    Computer,
    #[serde(rename = "server")]
    Server,
    #[serde(rename = "phone")]
    Phone,
}
impl AccountDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Computer => "computer",
            Self::Server => "server",
            Self::Phone => "phone",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountApproval {
    pub approval_id: AccountApprovalId,
    pub device_name: String,
    pub kind: AccountDeviceKind,
    pub number: String,
    pub asked_at: u64,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApprovalsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApprovalsResult {
    pub approvals: Vec<AccountApproval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_pending: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApproveParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
    pub number: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyConfirmParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
    pub number: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDenyParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDevice {
    pub device_id: CloudDeviceId,
    pub name: String,
    pub kind: AccountDeviceKind,
    pub this_device: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDevicesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDevicesResult {
    pub devices: Vec<AccountDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRemoveDeviceParams {
    pub request_id: String,
    pub device_id: CloudDeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyReplaceCodeParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyAcceptReplacedParams {
    pub request_id: String,
    pub version: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeySetServerAccessParams {
    pub request_id: String,
    pub on: bool,
    pub confirmed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlock {
    pub at: u64,
    pub what: String,
    pub task: String,
    pub allowed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlocksParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlocksResult {
    pub unlocks: Vec<AccountKeyUnlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudUsageErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
}
impl CloudUsageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudUsageAmount {
    pub used: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudUsage {
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub needs_username: bool,
    pub tier: NessaCloudTier,
    pub publishing: String,
    pub pages: CloudUsageAmount,
    pub live_seconds: CloudUsageAmount,
    pub stored_bytes: CloudUsageAmount,
    pub publishes_today: CloudUsageAmount,
    pub live_bytes: u64,
    pub page_bytes: u64,
    pub read_at: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TabKind {
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "chat")]
    Chat,
}
impl TabKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Chat => "chat",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabOpenParams {
    pub kind: TabKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabOpenResult {
    pub opens: Vec<TabKind>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TabErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "app_tabs_off")]
    AppTabsOff,
    #[serde(rename = "app_tab_not_its_own")]
    AppTabNotItsOwn,
    #[serde(rename = "forbidden")]
    Forbidden,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
}
impl TabErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::AppTabsOff => "app_tabs_off",
            Self::AppTabNotItsOwn => "app_tab_not_its_own",
            Self::Forbidden => "forbidden",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeCloud {
    #[serde(rename = "boat")]
    Boat,
    #[serde(rename = "modal")]
    Modal,
    #[serde(rename = "lambda")]
    Lambda,
}
impl ComputeCloud {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Modal => "modal",
            Self::Lambda => "lambda",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeErrorCode {
    #[serde(rename = "compute_not_configured")]
    ComputeNotConfigured,
    #[serde(rename = "compute_not_connected")]
    ComputeNotConnected,
    #[serde(rename = "compute_already_connected")]
    ComputeAlreadyConnected,
    #[serde(rename = "compute_in_use")]
    ComputeInUse,
    #[serde(rename = "compute_key_refused")]
    ComputeKeyRefused,
    #[serde(rename = "compute_account_refused")]
    ComputeAccountRefused,
    #[serde(rename = "compute_quota")]
    ComputeQuota,
    #[serde(rename = "compute_no_room")]
    ComputeNoRoom,
    #[serde(rename = "compute_shape_not_offered")]
    ComputeShapeNotOffered,
    #[serde(rename = "compute_out_of_bounds")]
    ComputeOutOfBounds,
    #[serde(rename = "compute_group_differs")]
    ComputeGroupDiffers,
    #[serde(rename = "compute_job_differs")]
    ComputeJobDiffers,
    #[serde(rename = "compute_rejected")]
    ComputeRejected,
    #[serde(rename = "compute_not_found")]
    ComputeNotFound,
    #[serde(rename = "compute_unavailable")]
    ComputeUnavailable,
    #[serde(rename = "compute_uncertain")]
    ComputeUncertain,
    #[serde(rename = "compute_left_running")]
    ComputeLeftRunning,
    #[serde(rename = "compute_unrecorded")]
    ComputeUnrecorded,
    #[serde(rename = "compute_storage_unavailable")]
    ComputeStorageUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
}
impl ComputeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeAlreadyConnected => "compute_already_connected",
            Self::ComputeInUse => "compute_in_use",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeAccountRefused => "compute_account_refused",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeShapeNotOffered => "compute_shape_not_offered",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeGroupDiffers => "compute_group_differs",
            Self::ComputeJobDiffers => "compute_job_differs",
            Self::ComputeRejected => "compute_rejected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeUnavailable => "compute_unavailable",
            Self::ComputeUncertain => "compute_uncertain",
            Self::ComputeLeftRunning => "compute_left_running",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAccount {
    pub cloud: ComputeCloud,
    pub connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_problem: Option<String>,
    pub ends_machines_itself: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAccounts {
    pub accounts: Vec<ComputeAccount>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeConnectParams {
    pub cloud: ComputeCloud,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeDisconnectParams {
    pub cloud: ComputeCloud,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_machines: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeCloudParams {
    pub cloud: ComputeCloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeOffer {
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    pub gpus: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents_per_hour: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeOffers {
    pub offers: Vec<ComputeOffer>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputePrice {
    pub cloud: ComputeCloud,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    pub gpus: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_gib: Option<u64>,
    pub micros_per_hour: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputePrices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_on: Option<String>,
    pub prices: Vec<ComputePrice>,
    pub complete: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeMachineState {
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "stopping")]
    Stopping,
    #[serde(rename = "broken")]
    Broken,
}
impl ComputeMachineState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Stopping => "stopping",
            Self::Broken => "broken",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeMachine {
    pub machine: u64,
    pub id: String,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    pub state: ComputeMachineState,
    pub ends_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroup {
    pub group: String,
    pub ready: bool,
    pub machines: Vec<ComputeMachine>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroupSummary {
    pub group: String,
    pub machines: u64,
    pub ready: bool,
    pub ends_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroups {
    pub groups: Vec<ComputeGroupSummary>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroupParams {
    pub cloud: ComputeCloud,
    pub group: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStartParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub size: u64,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStopResult {
    pub stopped: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAddresses {
    pub addresses: Vec<ComputeAddress>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAddress {
    pub machine: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeRunParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    pub seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeRunResult {
    pub code: i64,
    pub stdout: String,
    pub stderr: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStartJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
    pub script: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeReadJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
    pub from: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeJobState {
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "ended")]
    Ended,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "lost")]
    Lost,
}
impl ComputeJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Ended => "ended",
            Self::Stopped => "stopped",
            Self::Lost => "lost",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeJobRead {
    pub state: ComputeJobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
    pub output: String,
    pub output_bytes: u64,
}
pub const MAX_PEERS: usize = 64;
pub const MAX_ISSUE_COUNTS_PROJECTS: usize = 1024;
pub const MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS: usize = 8;
pub const MAX_CONNECTION_LIST_SUBSCRIPTIONS: usize = 2;
pub const MAX_CONNECTION_GRANT_SUBSCRIPTIONS: usize = 1;
pub const SUBSCRIPTION_DELIVERY_TIMEOUT_MS: u64 = 10000;
pub const MAX_CONNECTION_FOLLOWS: usize = 64;
pub const MAX_CONNECTION_FOLLOW_READS: usize = 4;
pub const FOLLOW_ASK_AGAIN_MS: u64 = 60000;
pub const CONVERSATION_SUBSCRIPTION_ID_PATTERN: &str = "^[1-9][0-9]{0,19}$";
pub const MIN_CONVERSATION_SUBSCRIPTION_ID_CHARACTERS: usize = 1;
pub const MAX_CONVERSATION_SUBSCRIPTION_ID_CHARACTERS: usize = 20;
pub const MIN_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = 1;
pub const MAX_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = 128;
pub const MAX_LIBRARY_PAGE: usize = 200;
pub const DEFAULT_LIBRARY_PAGE: usize = 50;
pub const MAX_LIBRARY_QUERY_CHARS: usize = 128;
pub const LIBRARY_PAGE_BYTES: usize = 49152;
/// Published `transcriptState` values. A view carrying any other is outside the contract.
pub const TRANSCRIPT_STATES: &[&str] = &[
    "not_loaded",
    "partial",
    "complete_empty",
    "complete",
    "stale",
    "unknown",
];
pub const MAX_APP_TRANSFER_BYTES: u64 = 3145728;
pub const MAX_APP_TRANSFER_PART_BYTES: usize = 32768;
pub const MAX_PRINCIPAL_ID_BYTES: usize = 256;
/// Published bound from the product schema.
pub const MAX_AUTH_CREDENTIAL_CHARACTERS: usize = 16384;
/// Published bound from the product schema.
pub const MAX_PRODUCT_CLIENT_ID_CHARACTERS: usize = 256;
/// Published bound from the product schema.
pub const MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS: usize = 256;
/// Published bound from the product schema.
pub const MAX_RUNTIME_REQUEST_ID_BYTES: usize = 256;
/// Published bound from the product schema.
pub const MAX_EXECUTABLE_PATH_BYTES: usize = 4096;
/// Published bound from the product schema.
pub const MIN_NATIVE_HOOKS_REQUEST_ID_CHARACTERS: usize = 1;
/// Published bound from the product schema.
pub const MAX_NATIVE_HOOKS_REQUEST_ID_BYTES: usize = 256;
/// Published bound from the product schema.
pub const MIN_LAUNCH_SOURCE_REQUEST_ID_CHARACTERS: usize = 1;
/// Published bound from the product schema.
pub const MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES: usize = 256;
/// Published bound from the product schema.
pub const MAX_PHYSICAL_RECORD_PAYLOAD_BYTES: usize = 65546;
/// Published bound from the product schema.
pub const MAX_RECORD_PAGE_RECORDS: usize = 16;
/// Published bound from the product schema.
pub const MAX_RECORD_PAGE_PAYLOAD_BYTES: usize = 65546;
/// Published bound from the product schema.
pub const MAX_RECORD_RESPONSE_BYTES: usize = 131072;
/// Published bound from the product schema.
pub const MAX_SAVED_TERMINAL_PROGRAMS: usize = 64;
/// Published bound from the product schema.
pub const MAX_LISTED_CREDENTIALS: usize = 1000;
/// Published bound from the product schema.
pub const MAX_LISTED_DIRECTORY_GRANTS: usize = 1000;
/// Published bound from the product schema.
pub const MAX_SHARE_PAGE: usize = 8;
/// Published bound from the product schema.
pub const MAX_REVIEW_RANGE_BYTES: usize = 32768;
/// Published bound from the product schema.
pub const MAX_LISTED_REVIEWS: usize = 144;
/// Published bound from the product schema.
pub const MAX_REVIEW_ENTRY_TOOL_NAME_BYTES: usize = 64;
/// Published bound from the product schema.
pub const MAX_QUESTION_ENTRY_MESSAGE_BYTES: usize = 48;
/// Published bound from the product schema.
pub const MAX_MCP_CONTEXT_BYTES: usize = 8192;
/// Published bound from the product schema.
pub const MIN_MCP_MESSAGE_CHARACTERS: usize = 1;
pub const MAX_VOICE_READ_PATH_CHARACTERS: usize = 1024;
pub const MAX_VOICE_READ_QUERY_CHARACTERS: usize = 200;
pub const MAX_VOICE_READ_OFFSET: usize = 9007199254740991;
pub const MAX_RUNTIME_NOTES: usize = 4;
pub const MAX_RUNTIME_NOTE_NAMES: usize = 8;
pub const RECHECKS_PER_WINDOW: usize = 6;
pub const REMEMBERED_RECHECKS: usize = 64;
pub const RECHECK_WINDOW_MS: u64 = 60000;
/// Published request-frame maximum from the product schema, in bytes.
pub const MAX_PAYLOAD_BYTES: i64 = 65536;
/// Published decimal shape from the product schema, including a view cursor position.
pub const DECIMAL_U64_PATTERN: &str = "^(0|[1-9][0-9]{0,19})$";
/// Published decimal width from the product schema, in characters.
pub const MAX_DECIMAL_U64_CHARACTERS: usize = 20;
/// Published passive read timing from the product schema, in milliseconds.
pub const PASSIVE_READ_TIMEOUT_MS: u64 = 10000;
/// Published passive read timing from the product schema, in milliseconds.
pub const PASSIVE_DELIVERY_TIMEOUT_MS: u64 = 30000;
/// Published passive read timing from the product schema, in milliseconds.
pub const PASSIVE_MIN_REQUEST_TIMEOUT_MS: u64 = 45000;
/// Event filter bounds published by the product schema.
pub const MIN_EVENT_SUBSCRIPTION_KINDS: usize = 1;
pub const MAX_EVENT_SUBSCRIPTION_KINDS: usize = 5;
pub const UNIQUE_EVENT_SUBSCRIPTION_KINDS: bool = true;
/// Optional event subscription fields whose published schema forbids explicit null.
pub const NON_NULL_EVENT_SUBSCRIPTION_OPTIONS: &[&str] = &["after", "replay", "kinds"];
pub mod product_method {
    pub const SESSION_AUTHENTICATE: &str = "session.authenticate";
    pub const AUTH_SESSION: &str = "auth.session";
    pub const SESSION_REFRESH: &str = "session.refresh";
    pub const SERVER_HEALTH: &str = "server.health";
    pub const SERVER_REACH: &str = "server.reach";
    pub const PROVIDERS_CLOSE_ISSUE: &str = "providers.closeIssue";
    pub const PROVIDERS_PROBE: &str = "providers.probe";
    pub const SERVER_ACTIVITY: &str = "server.activity";
    pub const SERVER_DRAIN: &str = "server.drain";
    pub const SERVER_REOPEN: &str = "server.reopen";
    pub const CREDENTIAL_ISSUE: &str = "credential.issue";
    pub const CREDENTIAL_ISSUE_WINDOW: &str = "credential.issueWindow";
    pub const CREDENTIAL_LIST: &str = "credential.list";
    pub const CREDENTIAL_REVOKE: &str = "credential.revoke";
    pub const GROUP_LIST: &str = "group.list";
    pub const GROUP_MEMBERS: &str = "group.members";
    pub const GROUP_CREATE: &str = "group.create";
    pub const PERSON_RENAME: &str = "person.rename";
    pub const PERSON_MEMBERSHIP: &str = "person.membership";
    pub const PERSON_INVITE: &str = "person.invite";
    pub const PERSON_INVITES: &str = "person.invites";
    pub const PERSON_WITHDRAW_INVITE: &str = "person.withdrawInvite";
    pub const PERSON_REMOVE: &str = "person.remove";
    pub const PERSON_RESTORE: &str = "person.restore";
    pub const PERSON_SET_ROLE: &str = "person.setRole";
    pub const GROUP_RENAME: &str = "group.rename";
    pub const GROUP_MOVE: &str = "group.move";
    pub const GROUP_DELETE: &str = "group.delete";
    pub const GROUP_ADD_MEMBER: &str = "group.addMember";
    pub const GROUP_REMOVE_MEMBER: &str = "group.removeMember";
    pub const BROWSER_LOGIN_CODE: &str = "browser.loginCode";
    pub const CONVERSATION_CREATE: &str = "conversation.create";
    pub const CONVERSATION_READ: &str = "conversation.read";
    pub const CONVERSATION_RECORDS_HEAD: &str = "conversation.recordsHead";
    pub const CONVERSATION_RECORDS_PAGE: &str = "conversation.recordsPage";
    pub const CONVERSATION_LIST: &str = "conversation.list";
    pub const CONVERSATION_OBSERVE: &str = "conversation.observe";
    pub const CONVERSATION_SEND: &str = "conversation.send";
    pub const CONVERSATION_STEER: &str = "conversation.steer";
    pub const CONVERSATION_REMOVE: &str = "conversation.remove";
    pub const CONVERSATION_STOP: &str = "conversation.stop";
    pub const CONVERSATION_RECEIPT: &str = "conversation.receipt";
    pub const CONVERSATION_MESSAGE: &str = "conversation.message";
    pub const CONVERSATION_MESSAGE_STATUS: &str = "conversation.messageStatus";
    pub const CONVERSATION_ANSWER: &str = "conversation.answer";
    pub const CONVERSATION_PERMISSION_REVIEW: &str = "conversation.permissionReview";
    pub const CONVERSATION_QUESTION_REVIEW: &str = "conversation.questionReview";
    pub const CONVERSATION_ANSWER_QUESTION: &str = "conversation.answerQuestion";
    pub const CONVERSATION_CANCEL: &str = "conversation.cancel";
    pub const CONVERSATION_CLOSE: &str = "conversation.close";
    pub const CONVERSATION_ARCHIVE: &str = "conversation.archive";
    pub const CONVERSATION_UNARCHIVE: &str = "conversation.unarchive";
    pub const CONVERSATION_RENAME: &str = "conversation.rename";
    pub const CONVERSATION_DECISIONS: &str = "conversation.decisions";
    pub const CONVERSATION_PAUSE_AUTO_PICK: &str = "conversation.pauseAutoPick";
    pub const DECISION_EXPLAIN: &str = "decision.explain";
    pub const DECISION_LOG: &str = "decision.log";
    pub const DECISION_OVERVIEW: &str = "decision.overview";
    pub const DECISION_HELPER_SETTINGS: &str = "decision.helperSettings";
    pub const DECISION_SET_HELPER: &str = "decision.setHelper";
    pub const DECISION_HELPER_QUEUE: &str = "decision.helperQueue";
    pub const DECISION_SHOW_ANYWAY: &str = "decision.showAnyway";
    pub const DECISION_FORGET_NOTE: &str = "decision.forgetNote";
    pub const PROJECT_RULES: &str = "project.rules";
    pub const RULE_CHANGE: &str = "rule.change";
    pub const CONVERSATION_DELETE: &str = "conversation.delete";
    pub const CONVERSATION_REORDER: &str = "conversation.reorder";
    pub const ARTIFACT_READ: &str = "artifact.read";
    pub const ARTIFACT_GET: &str = "artifact.get";
    pub const ARTIFACT_VERSIONS: &str = "artifact.versions";
    pub const ARTIFACT_LIBRARY: &str = "artifact.library";
    pub const ARTIFACT_OPENED: &str = "artifact.opened";
    pub const ARTIFACT_REVISE: &str = "artifact.revise";
    pub const ARTIFACT_SAVE: &str = "artifact.save";
    pub const TAB_OPEN: &str = "tab.open";
    pub const RECORD_LIST: &str = "record.list";
    pub const RECORD_READ: &str = "record.read";
    pub const RECORD_WRITE: &str = "record.write";
    pub const RECORD_DELETE: &str = "record.delete";
    pub const REFERENCE_OPEN: &str = "reference.open";
    pub const ARTIFACT_COMMENTS: &str = "artifact.comments";
    pub const ARTIFACT_REPLIES: &str = "artifact.replies";
    pub const ARTIFACT_COMMENT: &str = "artifact.comment";
    pub const ARTIFACT_REPLY: &str = "artifact.reply";
    pub const ARTIFACT_RESOLVE: &str = "artifact.resolve";
    pub const ATTACHMENT_BEGIN: &str = "attachment.begin";
    pub const ATTACHMENT_WRITE: &str = "attachment.write";
    pub const AGENT_ACCOUNT_LIST: &str = "agentAccount.list";
    pub const AGENT_ACCOUNT_ADD: &str = "agentAccount.add";
    pub const AGENT_ACCOUNT_RENAME: &str = "agentAccount.rename";
    pub const AGENT_ACCOUNT_SET_DEFAULT: &str = "agentAccount.setDefault";
    pub const AGENT_ACCOUNT_SET_KEY: &str = "agentAccount.setKey";
    pub const AGENT_ACCOUNT_REMOVE: &str = "agentAccount.remove";
    pub const AGENT_ACCOUNT_SIGN_IN_COMMAND: &str = "agentAccount.signInCommand";
    pub const AGENTS_LIST: &str = "agents.list";
    pub const AGENTS_DESCRIBE: &str = "agents.describe";
    pub const AGENTS_APPLY_LAUNCH_SOURCES: &str = "agents.applyLaunchSources";
    pub const AGENTS_SET_LAUNCH_SOURCE: &str = "agents.setLaunchSource";
    pub const AGENTS_SET_NATIVE_HOOKS: &str = "agents.setNativeHooks";
    pub const AGENTS_FOLLOW: &str = "agents.follow";
    pub const FOLLOWS_STOP: &str = "follows.stop";
    pub const AGENTS_RUNTIME_STATUS: &str = "agents.runtimeStatus";
    pub const AGENTS_RECHECK_RUNTIMES: &str = "agents.recheckRuntimes";
    pub const AGENTS_SET_EXECUTABLE_PATH: &str = "agents.setExecutablePath";
    pub const AGENTS_SET_ENABLED: &str = "agents.setEnabled";
    pub const CONVERSATION_SET_APPROVAL_MODE: &str = "conversation.setApprovalMode";
    pub const CONVERSATION_SET_USAGE_LIMIT_AUTO_CONTINUE: &str =
        "conversation.setUsageLimitAutoContinue";
    pub const CONVERSATION_CATALOGUE_HEAD: &str = "conversation.catalogueHead";
    pub const CONVERSATION_CATALOGUE_MANIFEST: &str = "conversation.catalogueManifest";
    pub const CONVERSATION_CATALOGUE_RESOLVE: &str = "conversation.catalogueResolve";
    pub const MCP_CALL_TOOL: &str = "mcp.callTool";
    pub const MCP_READ_RESOURCE: &str = "mcp.readResource";
    pub const MCP_RELEASE_APP: &str = "mcp.releaseApp";
    pub const MCP_SEND_MESSAGE: &str = "mcp.sendMessage";
    pub const MCP_UPDATE_MODEL_CONTEXT: &str = "mcp.updateModelContext";
    pub const MCP_SERVERS_LIST: &str = "mcpServers.list";
    pub const MCP_SERVERS_SAVE: &str = "mcpServers.save";
    pub const MCP_SERVERS_REMOVE: &str = "mcpServers.remove";
    pub const MCP_SERVERS_INSPECT: &str = "mcpServers.inspect";
    pub const MCP_SERVERS_AUTHORIZE: &str = "mcpServers.authorize";
    pub const MCP_SERVERS_REVOKE: &str = "mcpServers.revoke";
    pub const APPS_TRUSTED: &str = "apps.trusted";
    pub const APPS_UNTRUST: &str = "apps.untrust";
    pub const APPS_STARTER: &str = "apps.starter";
    pub const APPS_REVIEW: &str = "apps.review";
    pub const APPS_INSTALL: &str = "apps.install";
    pub const APPS_UPDATE: &str = "apps.update";
    pub const APPS_INSTALLED: &str = "apps.installed";
    pub const APPS_READ: &str = "apps.read";
    pub const APPS_CATALOGUE: &str = "apps.catalogue";
    pub const APPS_CATALOGUE_READ: &str = "apps.catalogueRead";
    pub const APPS_UNINSTALL: &str = "apps.uninstall";
    pub const APPS_APPROVE_VERSION: &str = "apps.approveVersion";
    pub const APPS_BLOCK_SOURCE: &str = "apps.blockSource";
    pub const APPS_SET_MOUNTED: &str = "apps.setMounted";
    pub const APPS_PERMISSIONS: &str = "apps.permissions";
    pub const APPS_SET_PERMISSION: &str = "apps.setPermission";
    pub const APPS_ISSUE_CREDENTIAL: &str = "apps.issueCredential";
    pub const APPS_REVOKE_CREDENTIALS: &str = "apps.revokeCredentials";
    pub const APPS_STOP: &str = "apps.stop";
    pub const APPS_TRANSFER_BEGIN: &str = "apps.transferBegin";
    pub const APPS_TRANSFER_WRITE: &str = "apps.transferWrite";
    pub const APPS_TRANSFER_READ: &str = "apps.transferRead";
    pub const PHONE_ENDPOINT: &str = "phone.endpoint";
    pub const PHONE_AUTHORIZE: &str = "phone.authorize";
    pub const PHONE_STATUS: &str = "phone.status";
    pub const PAIRING_CREATE: &str = "pairing.create";
    pub const PAIRING_PENDING: &str = "pairing.pending";
    pub const PAIRING_STATUS: &str = "pairing.status";
    pub const PAIRING_APPROVE: &str = "pairing.approve";
    pub const PAIRING_DENY: &str = "pairing.deny";
    pub const PAIRING_CANCEL: &str = "pairing.cancel";
    pub const PAIRING_SET_LINKING: &str = "pairing.setLinking";
    pub const PAIRING_SET_TUNNEL: &str = "pairing.setTunnel";
    pub const PAIRING_TUNNEL: &str = "pairing.tunnel";
    pub const GITHUB_LIVE_EVENTS: &str = "github.liveEvents";
    pub const GITHUB_STATUS: &str = "github.status";
    pub const GITHUB_CONNECT: &str = "github.connect";
    pub const DEVICES_LIST: &str = "devices.list";
    pub const GITHUB_CANCEL: &str = "github.cancel";
    pub const GITHUB_DISCONNECT: &str = "github.disconnect";
    pub const GITHUB_REPOSITORIES: &str = "github.repositories";
    pub const GITHUB_FEED: &str = "github.feed";
    pub const GITHUB_COMMENTS: &str = "github.comments";
    pub const GITHUB_ADD_COMMENT: &str = "github.addComment";
    pub const GITHUB_REACT_COMMENT: &str = "github.reactComment";
    pub const GITHUB_UNREACT_COMMENT: &str = "github.unreactComment";
    pub const PEER_ENROLL: &str = "peer.enroll";
    pub const PEER_LIST: &str = "peer.list";
    pub const PEER_FORGET: &str = "peer.forget";
    pub const PEER_RELAY: &str = "peer.relay";
    pub const PEER_FOLLOW: &str = "peer.follow";
    pub const REMOTE_LIST: &str = "remote.list";
    pub const REMOTE_ADD: &str = "remote.add";
    pub const REMOTE_REMOVE: &str = "remote.remove";
    pub const REMOTE_CREDENTIAL: &str = "remote.credential";
    pub const GRANTS_SUBSCRIBE: &str = "grants.subscribe";
    pub const GRANTS_PAGE: &str = "grants.page";
    pub const GRANTS_UNSUBSCRIBE: &str = "grants.unsubscribe";
    pub const CONVERSATION_SUBSCRIBE: &str = "conversation.subscribe";
    pub const CONVERSATION_SUBSCRIBE_LIST: &str = "conversation.subscribeList";
    pub const CONVERSATION_UNSUBSCRIBE: &str = "conversation.unsubscribe";
    pub const CONVERSATION_SHARE: &str = "conversation.share";
    pub const CONVERSATION_UNSHARE: &str = "conversation.unshare";
    pub const CONVERSATION_SHARES: &str = "conversation.shares";
    pub const DIRECTORY_SHARE: &str = "directory.share";
    pub const DIRECTORY_REVOKE: &str = "directory.revoke";
    pub const DIRECTORY_GRANTS: &str = "directory.grants";
    pub const CONVERSATION_PERMISSION_RULES: &str = "conversation.permissionRules";
    pub const CONVERSATION_REVOKE_PERMISSION_RULE: &str = "conversation.revokePermissionRule";
    pub const WORKSPACE_PUBLISH: &str = "workspace.publish";
    pub const WORKSPACE_ANSWER: &str = "workspace.answer";
    pub const WORKSPACE_READ: &str = "workspace.read";
    pub const WORKSPACE_ARRANGE: &str = "workspace.arrange";
    pub const WORKSPACE_CLOSE_PANE: &str = "workspace.closePane";
    pub const CHANNEL_CREATE: &str = "channel.create";
    pub const OWNER_TRANSFER: &str = "owner.transfer";
    pub const OWNER_CHOICES: &str = "owner.choices";
    pub const OWNER_PEOPLE: &str = "owner.people";
    pub const CHANNEL_LIST: &str = "channel.list";
    pub const CHANNEL_SET_COORDINATOR: &str = "channel.setCoordinator";
    pub const CHANNEL_SET_DEFAULTS: &str = "channel.setDefaults";
    pub const CHANNEL_SET_HOME: &str = "channel.setHome";
    pub const CHANNEL_FOLDER_PACK: &str = "channel.folderPack";
    pub const CHANNEL_FOLDER_READ: &str = "channel.folderRead";
    pub const CHANNEL_ICON: &str = "channel.icon";
    pub const CHANNEL_FOLDER_SEED: &str = "channel.folderSeed";
    pub const REPLY_STYLE_READ: &str = "replyStyle.read";
    pub const REPLY_STYLE_SET: &str = "replyStyle.set";
    pub const CONVERSATION_SUBSCRIBE_EVENTS: &str = "conversation.subscribeEvents";
    pub const CONVERSATION_READ_EARLIER: &str = "conversation.readEarlier";
    pub const CONVERSATION_WHOAMI: &str = "conversation.whoami";
    pub const CONVERSATION_READ_TRANSCRIPT: &str = "conversation.readTranscript";
    pub const CONVERSATION_SEARCH_TRANSCRIPT: &str = "conversation.searchTranscript";
    pub const CONVERSATION_READ_ATTACHMENT: &str = "conversation.readAttachment";
    pub const CONVERSATION_PEEK: &str = "conversation.peek";
    pub const CONVERSATION_SET_MODEL: &str = "conversation.setModel";
    pub const CONVERSATION_SWITCH_AGENT: &str = "conversation.switchAgent";
    pub const CONVERSATION_START_FRESH: &str = "conversation.startFresh";
    pub const CONVERSATION_FORK: &str = "conversation.fork";
    pub const VAULT_STATUS: &str = "vault.status";
    pub const VAULT_SETUP: &str = "vault.setup";
    pub const VAULT_UNLOCK: &str = "vault.unlock";
    pub const VAULT_CHANGE_PASSPHRASE: &str = "vault.changePassphrase";
    pub const VAULT_MAKE_RECOVERY_CODE: &str = "vault.makeRecoveryCode";
    pub const VAULT_CONFIRM_RECOVERY_CODE: &str = "vault.confirmRecoveryCode";
    pub const VAULT_UNLOCK_WITH_RECOVERY_CODE: &str = "vault.unlockWithRecoveryCode";
    pub const VAULT_LOCK: &str = "vault.lock";
    pub const BOAT_STATUS: &str = "boat.status";
    pub const BOAT_SAVE: &str = "boat.save";
    pub const BOAT_SIGN_IN: &str = "boat.signIn";
    pub const BOAT_CANCEL_SIGN_IN: &str = "boat.cancelSignIn";
    pub const BOAT_DISCONNECT: &str = "boat.disconnect";
    pub const AGENT37_STATUS: &str = "agent37.status";
    pub const AGENT37_SAVE: &str = "agent37.save";
    pub const AGENT37_DISCONNECT: &str = "agent37.disconnect";
    pub const CLOUD_READ: &str = "cloud.read";
    pub const CLOUD_CHOOSE: &str = "cloud.choose";
    pub const PREVIEW_OPEN: &str = "preview.open";
    pub const CLOUD_AWS_PROFILES: &str = "cloud.aws.profiles";
    pub const CLOUD_AWS_BEGIN: &str = "cloud.aws.begin";
    pub const CLOUD_AWS_READ: &str = "cloud.aws.read";
    pub const CLOUD_AWS_PLAN: &str = "cloud.aws.plan";
    pub const CLOUD_AWS_BACK: &str = "cloud.aws.back";
    pub const CLOUD_AWS_APPROVE: &str = "cloud.aws.approve";
    pub const CLOUD_AWS_REMOVE: &str = "cloud.aws.remove";
    pub const CLOUD_AWS_AGAIN: &str = "cloud.aws.again";
    pub const CLOUD_AWS_CLOSE: &str = "cloud.aws.close";
    pub const CLOUD_AWS_GATEWAY: &str = "cloud.aws.gateway";
    pub const CLOUD_BOXES_LIST: &str = "cloud.boxes.list";
    pub const CLOUD_BOXES_CREATE: &str = "cloud.boxes.create";
    pub const CLOUD_BOXES_ENSURE: &str = "cloud.boxes.ensure";
    pub const CLOUD_BOXES_WAKE: &str = "cloud.boxes.wake";
    pub const CLOUD_BOXES_SLEEP: &str = "cloud.boxes.sleep";
    pub const CLOUD_BOXES_RENAME: &str = "cloud.boxes.rename";
    pub const CLOUD_BOXES_DELETE: &str = "cloud.boxes.delete";
    pub const CONVERSATION_WEBHOOK_CURSOR: &str = "conversation.webhook.cursor";
    pub const CONVERSATION_WEBHOOK_RESET: &str = "conversation.webhook.reset";
    pub const CONVERSATION_RESET_SANDBOX: &str = "conversation.resetSandbox";
    pub const VOICE_STATUS: &str = "voice.status";
    pub const VOICE_SAVE_KEY: &str = "voice.saveKey";
    pub const VOICE_FORGET_KEY: &str = "voice.forgetKey";
    pub const VOICE_START_CALL: &str = "voice.startCall";
    pub const VOICE_READ: &str = "voice.read";
    pub const VOICE_RENEW_CALL: &str = "voice.renewCall";
    pub const VOICE_END_CALL: &str = "voice.endCall";
    pub const TERMINAL_OPEN: &str = "terminal.open";
    pub const TERMINAL_LIST: &str = "terminal.list";
    pub const TERMINAL_ATTACH: &str = "terminal.attach";
    pub const TERMINAL_FOCUS: &str = "terminal.focus";
    pub const TERMINAL_FIT: &str = "terminal.fit";
    pub const TERMINAL_DETACH: &str = "terminal.detach";
    pub const TERMINAL_INPUT: &str = "terminal.input";
    pub const TERMINAL_HISTORY: &str = "terminal.history";
    pub const TERMINAL_READ: &str = "terminal.read";
    pub const TERMINAL_CLOSE: &str = "terminal.close";
    pub const TERMINAL_RENAME: &str = "terminal.rename";
    pub const TERMINAL_RESUME_SETTINGS: &str = "terminal.resumeSettings";
    pub const TERMINAL_SET_RESUME_SETTINGS: &str = "terminal.setResumeSettings";
    pub const TERMINAL_FORGET_SAVED: &str = "terminal.forgetSaved";
    pub const ISSUE_CREATE: &str = "issue.create";
    pub const ISSUE_LIST: &str = "issue.list";
    pub const ISSUE_READ: &str = "issue.read";
    pub const ISSUE_SLOT: &str = "issue.slot";
    pub const ISSUE_SLOT_CALL: &str = "issue.slotCall";
    pub const ISSUE_SLOT_CLOSE: &str = "issue.slotClose";
    pub const ISSUE_READ_TEXT: &str = "issue.readText";
    pub const ISSUE_UPDATE: &str = "issue.update";
    pub const ISSUE_SET_STATUS: &str = "issue.setStatus";
    pub const ISSUE_HAND_OFF: &str = "issue.handOff";
    pub const ISSUE_SET_HELPER: &str = "issue.setHelper";
    pub const ISSUE_COMMENT: &str = "issue.comment";
    pub const ISSUE_LINK_EXTERNAL: &str = "issue.linkExternal";
    pub const CHANGES_READ: &str = "changes.read";
    pub const CHANGES_FILE: &str = "changes.file";
    pub const CHANGES_GUIDE_READ: &str = "changes.guide.read";
    pub const CHANGES_GUIDE_SET: &str = "changes.guide.set";
    pub const ISSUE_READ_SOURCE: &str = "issue.readSource";
    pub const ISSUE_SET_SOURCE: &str = "issue.setSource";
    pub const ISSUE_SYNC: &str = "issue.sync";
    pub const ISSUE_READ_GITHUB: &str = "issue.readGithub";
    pub const ISSUE_FOLLOW: &str = "issue.follow";
    pub const ISSUE_CHILDREN: &str = "issue.children";
    pub const SHARE_GRANT: &str = "share.grant";
    pub const SHARE_REVOKE: &str = "share.revoke";
    pub const SHARE_LIST: &str = "share.list";
    pub const SHARE_RECEIVED: &str = "share.received";
    pub const SHARE_CHATS: &str = "share.chats";
    pub const SHARE_CANDIDATES: &str = "share.candidates";
    pub const ORG_KEYS: &str = "org.keys";
    pub const ORG_ATTEST_GATEWAY: &str = "org.attestGateway";
    pub const ORG_ATTEST_SESSION: &str = "org.attestSession";
    pub const SHARE_OFFER: &str = "share.offer";
    pub const SHARE_OFFER_REVOKE: &str = "share.offerRevoke";
    pub const SHARE_OFFERS: &str = "share.offers";
    pub const ORG_LINK: &str = "org.link";
    pub const ORG_GATEWAY_PROOF: &str = "org.gatewayProof";
    pub const ORG_UNLINK: &str = "org.unlink";
    pub const ENTERPRISE_STATUS: &str = "enterprise.status";
    pub const ENTERPRISE_LEAVE: &str = "enterprise.leave";
    pub const ENTERPRISE_INSPECT_INVITE: &str = "enterprise.inspectInvite";
    pub const ENTERPRISE_JOIN: &str = "enterprise.join";
    pub const ENTERPRISE_REPIN: &str = "enterprise.repin";
    pub const ENTERPRISE_INVITES: &str = "enterprise.invites";
    pub const ENTERPRISE_PREPARE_ADMIN: &str = "enterprise.prepareAdmin";
    pub const ENTERPRISE_INVITE: &str = "enterprise.invite";
    pub const ENTERPRISE_WITHDRAW_INVITE: &str = "enterprise.withdrawInvite";
    pub const ENTERPRISE_REMOVE_ORG: &str = "enterprise.removeOrg";
    pub const ENTERPRISE_SET_POLICY: &str = "enterprise.setPolicy";
    pub const ENTERPRISE_SET_IDENTITY: &str = "enterprise.setIdentity";
    pub const ENTERPRISE_ADMINS_SET: &str = "enterprise.admins.set";
    pub const ENTERPRISE_PERSON_RENAME: &str = "enterprise.person.rename";
    pub const ENTERPRISE_PERSON_SUSPEND: &str = "enterprise.person.suspend";
    pub const ENTERPRISE_PERSON_REMOVE: &str = "enterprise.person.remove";
    pub const ENTERPRISE_PERSON_RESTORE: &str = "enterprise.person.restore";
    pub const ENTERPRISE_PEOPLE: &str = "enterprise.people";
    pub const ORG_POLICY_GET: &str = "org.policy.get";
    pub const ORG_POLICY_SET: &str = "org.policy.set";
    pub const DIRECTORY_SEARCH: &str = "directory.search";
    pub const DIRECTORY_TEAMS: &str = "directory.teams";
    pub const ORG_LINK_STATUS: &str = "org.linkStatus";
    pub const GUEST_REFRESH: &str = "guest.refresh";
    pub const GUEST_KEY: &str = "guest.key";
    pub const GUEST_DIAL: &str = "guest.dial";
    pub const GUEST_HANG_UP: &str = "guest.hangUp";
    pub const VISITOR_STATEMENT: &str = "visitor.statement";
    pub const BUDGET_LIST: &str = "budget.list";
    pub const BUDGET_SET: &str = "budget.set";
    pub const BUDGET_REMOVE: &str = "budget.remove";
    pub const MODEL_USAGE_LIST: &str = "modelUsage.list";
    pub const USAGE_SUMMARY: &str = "usage.summary";
    pub const MODEL_ACCOUNT_GET: &str = "modelAccount.get";
    pub const MODEL_ACCOUNT_SET_KEY: &str = "modelAccount.setKey";
    pub const MODEL_ACCOUNT_CLEAR_KEY: &str = "modelAccount.clearKey";
    pub const PROFILE_LIST: &str = "profile.list";
    pub const PROFILE_SAVE: &str = "profile.save";
    pub const PROFILE_REMOVE: &str = "profile.remove";
    pub const PROFILE_ATTACH_CONNECTOR: &str = "profile.attachConnector";
    pub const PROFILE_DETACH_CONNECTOR: &str = "profile.detachConnector";
    pub const CONNECTOR_LIST: &str = "connector.list";
    pub const CONNECTOR_CREATE: &str = "connector.create";
    pub const CONNECTOR_REMOVE: &str = "connector.remove";
    pub const CONVERSATION_SET_PROFILE: &str = "conversation.setProfile";
    pub const CONNECTOR_AUTHORIZE: &str = "connector.authorize";
    pub const CONNECTOR_REVOKE: &str = "connector.revoke";
    pub const GITHUB_APP_READ: &str = "githubApp.read";
    pub const GITHUB_APP_REGISTER: &str = "githubApp.register";
    pub const NESSA_CLOUD_STATUS: &str = "nessaCloud.status";
    pub const NESSA_CLOUD_SIGN_IN: &str = "nessaCloud.signIn";
    pub const NESSA_CLOUD_CANCEL_SIGN_IN: &str = "nessaCloud.cancelSignIn";
    pub const NESSA_CLOUD_DISCONNECT: &str = "nessaCloud.disconnect";
    pub const NESSA_CLOUD_HOOKS_LIST: &str = "nessaCloudHooks.list";
    pub const NESSA_CLOUD_HOOKS_CREATE: &str = "nessaCloudHooks.create";
    pub const NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET: &str = "nessaCloudHooks.setSigningSecret";
    pub const NESSA_CLOUD_HOOKS_REVOKE: &str = "nessaCloudHooks.revoke";
    pub const NESSA_CLOUD_HOOKS_DEAD_LETTERS: &str = "nessaCloudHooks.deadLetters";
    pub const NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER: &str = "nessaCloudHooks.dismissDeadLetter";
    pub const ARTIFACT_CREATE: &str = "artifact.create";
    pub const ARTIFACT_RENAME: &str = "artifact.rename";
    pub const ARTIFACT_MOVE: &str = "artifact.move";
    pub const ARTIFACT_DELETE: &str = "artifact.delete";
    pub const ARTIFACT_CHATS: &str = "artifact.chats";
    pub const ARTIFACT_LINK: &str = "artifact.link";
    pub const ARTIFACT_UNLINK: &str = "artifact.unlink";
    pub const ARTIFACT_FOLLOW: &str = "artifact.follow";
    pub const FOLDER_LIST: &str = "folder.list";
    pub const FOLDER_CREATE: &str = "folder.create";
    pub const FOLDER_RENAME: &str = "folder.rename";
    pub const FOLDER_MOVE: &str = "folder.move";
    pub const FOLDER_DELETE: &str = "folder.delete";
    pub const DOC_JOIN: &str = "doc.join";
    pub const DOC_KEEP: &str = "doc.keep";
    pub const DOC_PERSON_KEY: &str = "doc.personKey";
    pub const DOC_PART: &str = "doc.part";
    pub const DOC_CHANGE: &str = "doc.change";
    pub const DOC_PRESENCE: &str = "doc.presence";
    pub const DOC_DONE: &str = "doc.done";
    pub const DOC_LEAVE: &str = "doc.leave";
    pub const PAGE_LIST: &str = "page.list";
    pub const PAGE_FIND: &str = "page.find";
    pub const PAGE_READ: &str = "page.read";
    pub const PAGE_RELEASES: &str = "page.releases";
    pub const PAGE_SAVES: &str = "page.saves";
    pub const PAGE_VISITS: &str = "page.visits";
    pub const PAGE_PUBLISH: &str = "page.publish";
    pub const PAGE_RESTORE: &str = "page.restore";
    pub const PAGE_RESTORE_SAVE: &str = "page.restoreSave";
    pub const PAGE_SET_ACCESS: &str = "page.setAccess";
    pub const PAGE_REPLACE_LINK: &str = "page.replaceLink";
    pub const PAGE_SET_OPTIONS: &str = "page.setOptions";
    pub const PAGE_SET_LIVE: &str = "page.setLive";
    pub const PAGE_SET_SERVER_UNLOCK: &str = "page.setServerUnlock";
    pub const PAGE_TAKE_DOWN: &str = "page.takeDown";
    pub const PAGE_DELETE: &str = "page.delete";
    pub const PAGE_INVITE: &str = "page.invite";
    pub const PAGE_SET_ROLE: &str = "page.setRole";
    pub const PAGE_REMOVE_PERSON: &str = "page.removePerson";
    pub const PAGE_PUBLISH_DRAFT: &str = "page.publishDraft";
    pub const PAGE_CLOSE_DRAFT: &str = "page.closeDraft";
    pub const PAGE_PEOPLE: &str = "page.people";
    pub const PAGE_COPY: &str = "page.copy";
    pub const PAGE_CHECK_OUT: &str = "page.checkOut";
    pub const PAGE_STANDING: &str = "page.standing";
    pub const COPIES_STATUS: &str = "copies.status";
    pub const COPIES_SET: &str = "copies.set";
    pub const COPIES_SET_ARTIFACT: &str = "copies.setArtifact";
    pub const COPIES_COMPUTERS: &str = "copies.computers";
    pub const COPIES_LIST: &str = "copies.list";
    pub const COPIES_FIND: &str = "copies.find";
    pub const COPIES_READ: &str = "copies.read";
    pub const ACCOUNT_KEY_STATUS: &str = "accountKey.status";
    pub const ACCOUNT_KEY_CREATE: &str = "accountKey.create";
    pub const ACCOUNT_KEY_REQUEST_APPROVAL: &str = "accountKey.requestApproval";
    pub const ACCOUNT_KEY_CONFIRM_REQUEST: &str = "accountKey.confirmRequest";
    pub const ACCOUNT_KEY_CANCEL_REQUEST: &str = "accountKey.cancelRequest";
    pub const ACCOUNT_KEY_APPROVALS: &str = "accountKey.approvals";
    pub const ACCOUNT_KEY_APPROVE: &str = "accountKey.approve";
    pub const ACCOUNT_KEY_DENY: &str = "accountKey.deny";
    pub const ACCOUNT_KEY_RECOVER: &str = "accountKey.recover";
    pub const ACCOUNT_KEY_DEVICES: &str = "accountKey.devices";
    pub const ACCOUNT_KEY_REMOVE_DEVICE: &str = "accountKey.removeDevice";
    pub const ACCOUNT_KEY_REPLACE_CODE: &str = "accountKey.replaceCode";
    pub const ACCOUNT_KEY_ACCEPT_REPLACED: &str = "accountKey.acceptReplaced";
    pub const ACCOUNT_KEY_SET_SERVER_ACCESS: &str = "accountKey.setServerAccess";
    pub const ACCOUNT_KEY_UNLOCKS: &str = "accountKey.unlocks";
    pub const NESSA_CLOUD_USAGE: &str = "nessaCloud.usage";
    pub const COMPUTE_ACCOUNTS: &str = "compute.accounts";
    pub const COMPUTE_CONNECT: &str = "compute.connect";
    pub const COMPUTE_DISCONNECT: &str = "compute.disconnect";
    pub const COMPUTE_PRICES: &str = "compute.prices";
    pub const COMPUTE_OFFERS: &str = "compute.offers";
    pub const COMPUTE_GROUPS: &str = "compute.groups";
    pub const COMPUTE_GROUP: &str = "compute.group";
    pub const COMPUTE_START: &str = "compute.start";
    pub const COMPUTE_STOP: &str = "compute.stop";
    pub const COMPUTE_ADDRESSES: &str = "compute.addresses";
    pub const COMPUTE_RUN: &str = "compute.run";
    pub const COMPUTE_START_JOB: &str = "compute.startJob";
    pub const COMPUTE_READ_JOB: &str = "compute.readJob";
    pub const COMPUTE_STOP_JOB: &str = "compute.stopJob";
}
pub mod product_event {
    pub const SESSION_CHALLENGE: &str = "session.challenge";
    pub const SESSION_TERMINATED: &str = "session.terminated";
    pub const CONVERSATION_VIEW: &str = "conversation.view";
    pub const CONVERSATION_LISTED: &str = "conversation.listed";
    pub const FOLLOWS_CHANGED: &str = "follows.changed";
    pub const FOLLOWS_ENDED: &str = "follows.ended";
    pub const CONVERSATION_SUBSCRIPTION_ENDED: &str = "conversation.subscriptionEnded";
    pub const GRANTS_CHANGED: &str = "grants.changed";
    pub const GRANTS_SUBSCRIPTION_ENDED: &str = "grants.subscriptionEnded";
    pub const PERMISSION_REVIEW_WAITING: &str = "permission.reviewWaiting";
    pub const PAIRING_WAITING: &str = "pairing.waiting";
    pub const WORKSPACE_COMMAND: &str = "workspace.command";
    pub const CONVERSATION_EVENTS: &str = "conversation.events";
    pub const ARTIFACT_CHANGED: &str = "artifact.changed";
    pub const TERMINAL_OUTPUT: &str = "terminal.output";
    pub const TERMINAL_LISTED: &str = "terminal.listed";
    pub const RULE_CHANGED: &str = "rule.changed";
    pub const DOC_CHANGED: &str = "doc.changed";
    pub const DOC_PRESENCE: &str = "doc.presence";
    pub const DOC_ENDED: &str = "doc.ended";
}
pub fn wire_shape_session_challenge(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("minVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("maxVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("nonce").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("expiresAt").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object
            .keys()
            .all(|key| ["minVersion", "maxVersion", "nonce", "expiresAt"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_client_metadata(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("id").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.keys().all(|key| ["id"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_surface_kind(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| ["panel", "web", "desktop", "cli"].contains(&text))
}
pub fn wire_shape_product_surface(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("kind").is_some_and(|field| {
            let _ = field;
            wire_shape_product_surface_kind(field)
        }) && object.get("instance").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object
            .keys()
            .all(|key| ["kind", "instance"].contains(&key.as_str()))
    })
}
pub fn wire_shape_session_authenticate_params(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("minVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("maxVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("nonce").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("credential").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 16384)
        }) && object.get("client").is_some_and(|field| {
            let _ = field;
            wire_shape_product_client_metadata(field)
        }) && object.get("surface").is_some_and(|field| {
            let _ = field;
            wire_shape_product_surface(field)
        }) && object.keys().all(|key| {
            [
                "minVersion",
                "maxVersion",
                "nonce",
                "credential",
                "client",
                "surface",
            ]
            .contains(&key.as_str())
        })
    })
}
pub fn wire_shape_product_resource(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("organizationId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("id").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object
            .keys()
            .all(|key| ["organizationId", "id"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_grant(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("action").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("resource").is_some_and(|field| {
            let _ = field;
            wire_shape_product_resource(field)
        }) && object
            .keys()
            .all(|key| ["action", "resource"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_session_ready(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("version").is_some_and(|field| {
            let _ = field;
            field.as_u64() == Some(1)
        }) && object.get("gatewayId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("buildVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 64)
        }) && object.get("principalId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("organizationId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("membershipId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("credentialId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("audienceId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("expiresAt").is_some_and(|field| {
            let _ = field;
            field.is_null()
                || field
                    .as_u64()
                    .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("complete").is_some_and(|field| {
            let _ = field;
            field.as_bool() == Some(true)
        }) && object.get("grants").is_some_and(|field| {
            let _ = field;
            field.as_array().is_some_and(|items| {
                items.len() <= 65536 && items.iter().all(wire_shape_product_grant)
            })
        }) && object.get("methods").is_some_and(|field| {
            let _ = field;
            field.as_array().is_some_and(|items| {
                items.len() <= 459
                    && items.iter().all(|item| {
                        let _ = item;
                        item.is_string()
                    })
            })
        }) && object.keys().all(|key| {
            [
                "version",
                "gatewayId",
                "buildVersion",
                "principalId",
                "organizationId",
                "membershipId",
                "credentialId",
                "audienceId",
                "expiresAt",
                "complete",
                "grants",
                "methods",
            ]
            .contains(&key.as_str())
        })
    })
}
pub const PRODUCT_HANDSHAKE_METHOD: &str = "session.authenticate";
pub const PRODUCT_READY_METHODS: &[&str] = &[
    "auth.session",
    "session.refresh",
    "server.health",
    "server.reach",
    "providers.closeIssue",
    "providers.probe",
    "server.activity",
    "server.drain",
    "server.reopen",
    "credential.issue",
    "credential.issueWindow",
    "credential.list",
    "credential.revoke",
    "group.list",
    "group.members",
    "group.create",
    "person.rename",
    "person.membership",
    "person.invite",
    "person.invites",
    "person.withdrawInvite",
    "person.remove",
    "person.restore",
    "person.setRole",
    "group.rename",
    "group.move",
    "group.delete",
    "group.addMember",
    "group.removeMember",
    "browser.loginCode",
    "conversation.create",
    "conversation.read",
    "conversation.recordsHead",
    "conversation.recordsPage",
    "conversation.list",
    "conversation.observe",
    "conversation.send",
    "conversation.steer",
    "conversation.remove",
    "conversation.stop",
    "conversation.receipt",
    "conversation.message",
    "conversation.messageStatus",
    "conversation.answer",
    "conversation.permissionReview",
    "conversation.questionReview",
    "conversation.answerQuestion",
    "conversation.cancel",
    "conversation.close",
    "conversation.archive",
    "conversation.unarchive",
    "conversation.rename",
    "conversation.decisions",
    "conversation.pauseAutoPick",
    "decision.explain",
    "decision.log",
    "decision.overview",
    "decision.helperSettings",
    "decision.setHelper",
    "decision.helperQueue",
    "decision.showAnyway",
    "decision.forgetNote",
    "project.rules",
    "rule.change",
    "conversation.delete",
    "conversation.reorder",
    "artifact.read",
    "artifact.get",
    "artifact.versions",
    "artifact.library",
    "artifact.opened",
    "artifact.revise",
    "artifact.save",
    "tab.open",
    "record.list",
    "record.read",
    "record.write",
    "record.delete",
    "reference.open",
    "artifact.comments",
    "artifact.replies",
    "artifact.comment",
    "artifact.reply",
    "artifact.resolve",
    "attachment.begin",
    "attachment.write",
    "agentAccount.list",
    "agentAccount.add",
    "agentAccount.rename",
    "agentAccount.setDefault",
    "agentAccount.setKey",
    "agentAccount.remove",
    "agentAccount.signInCommand",
    "agents.list",
    "agents.describe",
    "agents.applyLaunchSources",
    "agents.setLaunchSource",
    "agents.setNativeHooks",
    "agents.follow",
    "follows.stop",
    "agents.runtimeStatus",
    "agents.recheckRuntimes",
    "agents.setExecutablePath",
    "agents.setEnabled",
    "conversation.setApprovalMode",
    "conversation.setUsageLimitAutoContinue",
    "conversation.catalogueHead",
    "conversation.catalogueManifest",
    "conversation.catalogueResolve",
    "mcp.callTool",
    "mcp.readResource",
    "mcp.releaseApp",
    "mcp.sendMessage",
    "mcp.updateModelContext",
    "mcpServers.list",
    "mcpServers.save",
    "mcpServers.remove",
    "mcpServers.inspect",
    "mcpServers.authorize",
    "mcpServers.revoke",
    "apps.trusted",
    "apps.untrust",
    "apps.starter",
    "apps.review",
    "apps.install",
    "apps.update",
    "apps.installed",
    "apps.read",
    "apps.catalogue",
    "apps.catalogueRead",
    "apps.uninstall",
    "apps.approveVersion",
    "apps.blockSource",
    "apps.setMounted",
    "apps.permissions",
    "apps.setPermission",
    "apps.issueCredential",
    "apps.revokeCredentials",
    "apps.stop",
    "apps.transferBegin",
    "apps.transferWrite",
    "apps.transferRead",
    "phone.endpoint",
    "phone.authorize",
    "phone.status",
    "pairing.create",
    "pairing.pending",
    "pairing.status",
    "pairing.approve",
    "pairing.deny",
    "pairing.cancel",
    "pairing.setLinking",
    "pairing.setTunnel",
    "pairing.tunnel",
    "github.liveEvents",
    "github.status",
    "github.connect",
    "devices.list",
    "github.cancel",
    "github.disconnect",
    "github.repositories",
    "github.feed",
    "github.comments",
    "github.addComment",
    "github.reactComment",
    "github.unreactComment",
    "peer.enroll",
    "peer.list",
    "peer.forget",
    "peer.relay",
    "peer.follow",
    "remote.list",
    "remote.add",
    "remote.remove",
    "remote.credential",
    "grants.subscribe",
    "grants.page",
    "grants.unsubscribe",
    "conversation.subscribe",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "conversation.share",
    "conversation.unshare",
    "conversation.shares",
    "directory.share",
    "directory.revoke",
    "directory.grants",
    "conversation.permissionRules",
    "conversation.revokePermissionRule",
    "workspace.publish",
    "workspace.answer",
    "workspace.read",
    "workspace.arrange",
    "workspace.closePane",
    "channel.create",
    "owner.transfer",
    "owner.choices",
    "owner.people",
    "channel.list",
    "channel.setCoordinator",
    "channel.setDefaults",
    "channel.setHome",
    "channel.folderPack",
    "channel.folderRead",
    "channel.icon",
    "channel.folderSeed",
    "replyStyle.read",
    "replyStyle.set",
    "conversation.subscribeEvents",
    "conversation.readEarlier",
    "conversation.whoami",
    "conversation.readTranscript",
    "conversation.searchTranscript",
    "conversation.readAttachment",
    "conversation.peek",
    "conversation.setModel",
    "conversation.switchAgent",
    "conversation.startFresh",
    "conversation.fork",
    "vault.status",
    "vault.setup",
    "vault.unlock",
    "vault.changePassphrase",
    "vault.makeRecoveryCode",
    "vault.confirmRecoveryCode",
    "vault.unlockWithRecoveryCode",
    "vault.lock",
    "boat.status",
    "boat.save",
    "boat.signIn",
    "boat.cancelSignIn",
    "boat.disconnect",
    "agent37.status",
    "agent37.save",
    "agent37.disconnect",
    "cloud.read",
    "cloud.choose",
    "preview.open",
    "cloud.aws.profiles",
    "cloud.aws.begin",
    "cloud.aws.read",
    "cloud.aws.plan",
    "cloud.aws.back",
    "cloud.aws.approve",
    "cloud.aws.remove",
    "cloud.aws.again",
    "cloud.aws.close",
    "cloud.aws.gateway",
    "cloud.boxes.list",
    "cloud.boxes.create",
    "cloud.boxes.ensure",
    "cloud.boxes.wake",
    "cloud.boxes.sleep",
    "cloud.boxes.rename",
    "cloud.boxes.delete",
    "conversation.webhook.cursor",
    "conversation.webhook.reset",
    "conversation.resetSandbox",
    "voice.status",
    "voice.saveKey",
    "voice.forgetKey",
    "voice.startCall",
    "voice.read",
    "voice.renewCall",
    "voice.endCall",
    "terminal.open",
    "terminal.list",
    "terminal.attach",
    "terminal.focus",
    "terminal.fit",
    "terminal.detach",
    "terminal.input",
    "terminal.history",
    "terminal.read",
    "terminal.close",
    "terminal.rename",
    "terminal.resumeSettings",
    "terminal.setResumeSettings",
    "terminal.forgetSaved",
    "issue.create",
    "issue.list",
    "issue.read",
    "issue.slot",
    "issue.slotCall",
    "issue.slotClose",
    "issue.readText",
    "issue.update",
    "issue.setStatus",
    "issue.handOff",
    "issue.setHelper",
    "issue.comment",
    "issue.linkExternal",
    "changes.read",
    "changes.file",
    "changes.guide.read",
    "changes.guide.set",
    "issue.readSource",
    "issue.setSource",
    "issue.sync",
    "issue.readGithub",
    "issue.follow",
    "issue.children",
    "share.grant",
    "share.revoke",
    "share.list",
    "share.received",
    "share.chats",
    "share.candidates",
    "org.keys",
    "org.attestGateway",
    "org.attestSession",
    "share.offer",
    "share.offerRevoke",
    "share.offers",
    "org.link",
    "org.gatewayProof",
    "org.unlink",
    "enterprise.status",
    "enterprise.leave",
    "enterprise.inspectInvite",
    "enterprise.join",
    "enterprise.repin",
    "enterprise.invites",
    "enterprise.prepareAdmin",
    "enterprise.invite",
    "enterprise.withdrawInvite",
    "enterprise.removeOrg",
    "enterprise.setPolicy",
    "enterprise.setIdentity",
    "enterprise.admins.set",
    "enterprise.person.rename",
    "enterprise.person.suspend",
    "enterprise.person.remove",
    "enterprise.person.restore",
    "enterprise.people",
    "org.policy.get",
    "org.policy.set",
    "directory.search",
    "directory.teams",
    "org.linkStatus",
    "guest.refresh",
    "guest.key",
    "guest.dial",
    "guest.hangUp",
    "visitor.statement",
    "budget.list",
    "budget.set",
    "budget.remove",
    "modelUsage.list",
    "usage.summary",
    "modelAccount.get",
    "modelAccount.setKey",
    "modelAccount.clearKey",
    "profile.list",
    "profile.save",
    "profile.remove",
    "profile.attachConnector",
    "profile.detachConnector",
    "connector.list",
    "connector.create",
    "connector.remove",
    "conversation.setProfile",
    "connector.authorize",
    "connector.revoke",
    "githubApp.read",
    "githubApp.register",
    "nessaCloud.status",
    "nessaCloud.signIn",
    "nessaCloud.cancelSignIn",
    "nessaCloud.disconnect",
    "nessaCloudHooks.list",
    "nessaCloudHooks.create",
    "nessaCloudHooks.setSigningSecret",
    "nessaCloudHooks.revoke",
    "nessaCloudHooks.deadLetters",
    "nessaCloudHooks.dismissDeadLetter",
    "artifact.create",
    "artifact.rename",
    "artifact.move",
    "artifact.delete",
    "artifact.chats",
    "artifact.link",
    "artifact.unlink",
    "artifact.follow",
    "folder.list",
    "folder.create",
    "folder.rename",
    "folder.move",
    "folder.delete",
    "doc.join",
    "doc.keep",
    "doc.personKey",
    "doc.part",
    "doc.change",
    "doc.presence",
    "doc.done",
    "doc.leave",
    "page.list",
    "page.find",
    "page.read",
    "page.releases",
    "page.saves",
    "page.visits",
    "page.publish",
    "page.restore",
    "page.restoreSave",
    "page.setAccess",
    "page.replaceLink",
    "page.setOptions",
    "page.setLive",
    "page.setServerUnlock",
    "page.takeDown",
    "page.delete",
    "page.invite",
    "page.setRole",
    "page.removePerson",
    "page.publishDraft",
    "page.closeDraft",
    "page.people",
    "page.copy",
    "page.checkOut",
    "page.standing",
    "copies.status",
    "copies.set",
    "copies.setArtifact",
    "copies.computers",
    "copies.list",
    "copies.find",
    "copies.read",
    "accountKey.status",
    "accountKey.create",
    "accountKey.requestApproval",
    "accountKey.confirmRequest",
    "accountKey.cancelRequest",
    "accountKey.approvals",
    "accountKey.approve",
    "accountKey.deny",
    "accountKey.recover",
    "accountKey.devices",
    "accountKey.removeDevice",
    "accountKey.replaceCode",
    "accountKey.acceptReplaced",
    "accountKey.setServerAccess",
    "accountKey.unlocks",
    "nessaCloud.usage",
    "compute.accounts",
    "compute.connect",
    "compute.disconnect",
    "compute.prices",
    "compute.offers",
    "compute.groups",
    "compute.group",
    "compute.start",
    "compute.stop",
    "compute.addresses",
    "compute.run",
    "compute.startJob",
    "compute.readJob",
    "compute.stopJob",
];
/// The grant Cedar is asked for before this method is dispatched.
pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}
/// A method `protocol/product/manifest.json` declares.
///
/// Generated: the manifest is the only list of methods, and this enum is
/// how the gateway names one once a frame is read. A method with no route
/// in an exhaustive match does not compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    SessionAuthenticate,
    AuthSession,
    SessionRefresh,
    ServerHealth,
    ServerReach,
    ProvidersCloseIssue,
    ProvidersProbe,
    ServerActivity,
    ServerDrain,
    ServerReopen,
    CredentialIssue,
    CredentialIssueWindow,
    CredentialList,
    CredentialRevoke,
    GroupList,
    GroupMembers,
    GroupCreate,
    PersonRename,
    PersonMembership,
    PersonInvite,
    PersonInvites,
    PersonWithdrawInvite,
    PersonRemove,
    PersonRestore,
    PersonSetRole,
    GroupRename,
    GroupMove,
    GroupDelete,
    GroupAddMember,
    GroupRemoveMember,
    BrowserLoginCode,
    ConversationCreate,
    ConversationRead,
    ConversationRecordsHead,
    ConversationRecordsPage,
    ConversationList,
    ConversationObserve,
    ConversationSend,
    ConversationSteer,
    ConversationRemove,
    ConversationStop,
    ConversationReceipt,
    ConversationMessage,
    ConversationMessageStatus,
    ConversationAnswer,
    ConversationPermissionReview,
    ConversationQuestionReview,
    ConversationAnswerQuestion,
    ConversationCancel,
    ConversationClose,
    ConversationArchive,
    ConversationUnarchive,
    ConversationRename,
    ConversationDecisions,
    ConversationPauseAutoPick,
    DecisionExplain,
    DecisionLog,
    DecisionOverview,
    DecisionHelperSettings,
    DecisionSetHelper,
    DecisionHelperQueue,
    DecisionShowAnyway,
    DecisionForgetNote,
    ProjectRules,
    RuleChange,
    ConversationDelete,
    ConversationReorder,
    ArtifactRead,
    ArtifactGet,
    ArtifactVersions,
    ArtifactLibrary,
    ArtifactOpened,
    ArtifactRevise,
    ArtifactSave,
    TabOpen,
    RecordList,
    RecordRead,
    RecordWrite,
    RecordDelete,
    ReferenceOpen,
    ArtifactComments,
    ArtifactReplies,
    ArtifactComment,
    ArtifactReply,
    ArtifactResolve,
    AttachmentBegin,
    AttachmentWrite,
    AgentAccountList,
    AgentAccountAdd,
    AgentAccountRename,
    AgentAccountSetDefault,
    AgentAccountSetKey,
    AgentAccountRemove,
    AgentAccountSignInCommand,
    AgentsList,
    AgentsDescribe,
    AgentsApplyLaunchSources,
    AgentsSetLaunchSource,
    AgentsSetNativeHooks,
    AgentsFollow,
    FollowsStop,
    AgentsRuntimeStatus,
    AgentsRecheckRuntimes,
    AgentsSetExecutablePath,
    AgentsSetEnabled,
    ConversationSetApprovalMode,
    ConversationSetUsageLimitAutoContinue,
    ConversationCatalogueHead,
    ConversationCatalogueManifest,
    ConversationCatalogueResolve,
    McpCallTool,
    McpReadResource,
    McpReleaseApp,
    McpSendMessage,
    McpUpdateModelContext,
    McpServersList,
    McpServersSave,
    McpServersRemove,
    McpServersInspect,
    McpServersAuthorize,
    McpServersRevoke,
    AppsTrusted,
    AppsUntrust,
    AppsStarter,
    AppsReview,
    AppsInstall,
    AppsUpdate,
    AppsInstalled,
    AppsRead,
    AppsCatalogue,
    AppsCatalogueRead,
    AppsUninstall,
    AppsApproveVersion,
    AppsBlockSource,
    AppsSetMounted,
    AppsPermissions,
    AppsSetPermission,
    AppsIssueCredential,
    AppsRevokeCredentials,
    AppsStop,
    AppsTransferBegin,
    AppsTransferWrite,
    AppsTransferRead,
    PhoneEndpoint,
    PhoneAuthorize,
    PhoneStatus,
    PairingCreate,
    PairingPending,
    PairingStatus,
    PairingApprove,
    PairingDeny,
    PairingCancel,
    PairingSetLinking,
    PairingSetTunnel,
    PairingTunnel,
    GithubLiveEvents,
    GithubStatus,
    GithubConnect,
    DevicesList,
    GithubCancel,
    GithubDisconnect,
    GithubRepositories,
    GithubFeed,
    GithubComments,
    GithubAddComment,
    GithubReactComment,
    GithubUnreactComment,
    PeerEnroll,
    PeerList,
    PeerForget,
    PeerRelay,
    PeerFollow,
    RemoteList,
    RemoteAdd,
    RemoteRemove,
    RemoteCredential,
    GrantsSubscribe,
    GrantsPage,
    GrantsUnsubscribe,
    ConversationSubscribe,
    ConversationSubscribeList,
    ConversationUnsubscribe,
    ConversationShare,
    ConversationUnshare,
    ConversationShares,
    DirectoryShare,
    DirectoryRevoke,
    DirectoryGrants,
    ConversationPermissionRules,
    ConversationRevokePermissionRule,
    WorkspacePublish,
    WorkspaceAnswer,
    WorkspaceRead,
    WorkspaceArrange,
    WorkspaceClosePane,
    ChannelCreate,
    OwnerTransfer,
    OwnerChoices,
    OwnerPeople,
    ChannelList,
    ChannelSetCoordinator,
    ChannelSetDefaults,
    ChannelSetHome,
    ChannelFolderPack,
    ChannelFolderRead,
    ChannelIcon,
    ChannelFolderSeed,
    ReplyStyleRead,
    ReplyStyleSet,
    ConversationSubscribeEvents,
    ConversationReadEarlier,
    ConversationWhoami,
    ConversationReadTranscript,
    ConversationSearchTranscript,
    ConversationReadAttachment,
    ConversationPeek,
    ConversationSetModel,
    ConversationSwitchAgent,
    ConversationStartFresh,
    ConversationFork,
    VaultStatus,
    VaultSetup,
    VaultUnlock,
    VaultChangePassphrase,
    VaultMakeRecoveryCode,
    VaultConfirmRecoveryCode,
    VaultUnlockWithRecoveryCode,
    VaultLock,
    BoatStatus,
    BoatSave,
    BoatSignIn,
    BoatCancelSignIn,
    BoatDisconnect,
    Agent37Status,
    Agent37Save,
    Agent37Disconnect,
    CloudRead,
    CloudChoose,
    PreviewOpen,
    CloudAwsProfiles,
    CloudAwsBegin,
    CloudAwsRead,
    CloudAwsPlan,
    CloudAwsBack,
    CloudAwsApprove,
    CloudAwsRemove,
    CloudAwsAgain,
    CloudAwsClose,
    CloudAwsGateway,
    CloudBoxesList,
    CloudBoxesCreate,
    CloudBoxesEnsure,
    CloudBoxesWake,
    CloudBoxesSleep,
    CloudBoxesRename,
    CloudBoxesDelete,
    ConversationWebhookCursor,
    ConversationWebhookReset,
    ConversationResetSandbox,
    VoiceStatus,
    VoiceSaveKey,
    VoiceForgetKey,
    VoiceStartCall,
    VoiceRead,
    VoiceRenewCall,
    VoiceEndCall,
    TerminalOpen,
    TerminalList,
    TerminalAttach,
    TerminalFocus,
    TerminalFit,
    TerminalDetach,
    TerminalInput,
    TerminalHistory,
    TerminalRead,
    TerminalClose,
    TerminalRename,
    TerminalResumeSettings,
    TerminalSetResumeSettings,
    TerminalForgetSaved,
    IssueCreate,
    IssueList,
    IssueRead,
    IssueSlot,
    IssueSlotCall,
    IssueSlotClose,
    IssueReadText,
    IssueUpdate,
    IssueSetStatus,
    IssueHandOff,
    IssueSetHelper,
    IssueComment,
    IssueLinkExternal,
    ChangesRead,
    ChangesFile,
    ChangesGuideRead,
    ChangesGuideSet,
    IssueReadSource,
    IssueSetSource,
    IssueSync,
    IssueReadGithub,
    IssueFollow,
    IssueChildren,
    ShareGrant,
    ShareRevoke,
    ShareList,
    ShareReceived,
    ShareChats,
    ShareCandidates,
    OrgKeys,
    OrgAttestGateway,
    OrgAttestSession,
    ShareOffer,
    ShareOfferRevoke,
    ShareOffers,
    OrgLink,
    OrgGatewayProof,
    OrgUnlink,
    EnterpriseStatus,
    EnterpriseLeave,
    EnterpriseInspectInvite,
    EnterpriseJoin,
    EnterpriseRepin,
    EnterpriseInvites,
    EnterprisePrepareAdmin,
    EnterpriseInvite,
    EnterpriseWithdrawInvite,
    EnterpriseRemoveOrg,
    EnterpriseSetPolicy,
    EnterpriseSetIdentity,
    EnterpriseAdminsSet,
    EnterprisePersonRename,
    EnterprisePersonSuspend,
    EnterprisePersonRemove,
    EnterprisePersonRestore,
    EnterprisePeople,
    OrgPolicyGet,
    OrgPolicySet,
    DirectorySearch,
    DirectoryTeams,
    OrgLinkStatus,
    GuestRefresh,
    GuestKey,
    GuestDial,
    GuestHangUp,
    VisitorStatement,
    BudgetList,
    BudgetSet,
    BudgetRemove,
    ModelUsageList,
    UsageSummary,
    ModelAccountGet,
    ModelAccountSetKey,
    ModelAccountClearKey,
    ProfileList,
    ProfileSave,
    ProfileRemove,
    ProfileAttachConnector,
    ProfileDetachConnector,
    ConnectorList,
    ConnectorCreate,
    ConnectorRemove,
    ConversationSetProfile,
    ConnectorAuthorize,
    ConnectorRevoke,
    GithubAppRead,
    GithubAppRegister,
    NessaCloudStatus,
    NessaCloudSignIn,
    NessaCloudCancelSignIn,
    NessaCloudDisconnect,
    NessaCloudHooksList,
    NessaCloudHooksCreate,
    NessaCloudHooksSetSigningSecret,
    NessaCloudHooksRevoke,
    NessaCloudHooksDeadLetters,
    NessaCloudHooksDismissDeadLetter,
    ArtifactCreate,
    ArtifactRename,
    ArtifactMove,
    ArtifactDelete,
    ArtifactChats,
    ArtifactLink,
    ArtifactUnlink,
    ArtifactFollow,
    FolderList,
    FolderCreate,
    FolderRename,
    FolderMove,
    FolderDelete,
    DocJoin,
    DocKeep,
    DocPersonKey,
    DocPart,
    DocChange,
    DocPresence,
    DocDone,
    DocLeave,
    PageList,
    PageFind,
    PageRead,
    PageReleases,
    PageSaves,
    PageVisits,
    PagePublish,
    PageRestore,
    PageRestoreSave,
    PageSetAccess,
    PageReplaceLink,
    PageSetOptions,
    PageSetLive,
    PageSetServerUnlock,
    PageTakeDown,
    PageDelete,
    PageInvite,
    PageSetRole,
    PageRemovePerson,
    PagePublishDraft,
    PageCloseDraft,
    PagePeople,
    PageCopy,
    PageCheckOut,
    PageStanding,
    CopiesStatus,
    CopiesSet,
    CopiesSetArtifact,
    CopiesComputers,
    CopiesList,
    CopiesFind,
    CopiesRead,
    AccountKeyStatus,
    AccountKeyCreate,
    AccountKeyRequestApproval,
    AccountKeyConfirmRequest,
    AccountKeyCancelRequest,
    AccountKeyApprovals,
    AccountKeyApprove,
    AccountKeyDeny,
    AccountKeyRecover,
    AccountKeyDevices,
    AccountKeyRemoveDevice,
    AccountKeyReplaceCode,
    AccountKeyAcceptReplaced,
    AccountKeySetServerAccess,
    AccountKeyUnlocks,
    NessaCloudUsage,
    ComputeAccounts,
    ComputeConnect,
    ComputeDisconnect,
    ComputePrices,
    ComputeOffers,
    ComputeGroups,
    ComputeGroup,
    ComputeStart,
    ComputeStop,
    ComputeAddresses,
    ComputeRun,
    ComputeStartJob,
    ComputeReadJob,
    ComputeStopJob,
}

impl ProductMethod {
    /// Every method, in manifest order.
    pub const ALL: &'static [ProductMethod] = &[
        ProductMethod::SessionAuthenticate,
        ProductMethod::AuthSession,
        ProductMethod::SessionRefresh,
        ProductMethod::ServerHealth,
        ProductMethod::ServerReach,
        ProductMethod::ProvidersCloseIssue,
        ProductMethod::ProvidersProbe,
        ProductMethod::ServerActivity,
        ProductMethod::ServerDrain,
        ProductMethod::ServerReopen,
        ProductMethod::CredentialIssue,
        ProductMethod::CredentialIssueWindow,
        ProductMethod::CredentialList,
        ProductMethod::CredentialRevoke,
        ProductMethod::GroupList,
        ProductMethod::GroupMembers,
        ProductMethod::GroupCreate,
        ProductMethod::PersonRename,
        ProductMethod::PersonMembership,
        ProductMethod::PersonInvite,
        ProductMethod::PersonInvites,
        ProductMethod::PersonWithdrawInvite,
        ProductMethod::PersonRemove,
        ProductMethod::PersonRestore,
        ProductMethod::PersonSetRole,
        ProductMethod::GroupRename,
        ProductMethod::GroupMove,
        ProductMethod::GroupDelete,
        ProductMethod::GroupAddMember,
        ProductMethod::GroupRemoveMember,
        ProductMethod::BrowserLoginCode,
        ProductMethod::ConversationCreate,
        ProductMethod::ConversationRead,
        ProductMethod::ConversationRecordsHead,
        ProductMethod::ConversationRecordsPage,
        ProductMethod::ConversationList,
        ProductMethod::ConversationObserve,
        ProductMethod::ConversationSend,
        ProductMethod::ConversationSteer,
        ProductMethod::ConversationRemove,
        ProductMethod::ConversationStop,
        ProductMethod::ConversationReceipt,
        ProductMethod::ConversationMessage,
        ProductMethod::ConversationMessageStatus,
        ProductMethod::ConversationAnswer,
        ProductMethod::ConversationPermissionReview,
        ProductMethod::ConversationQuestionReview,
        ProductMethod::ConversationAnswerQuestion,
        ProductMethod::ConversationCancel,
        ProductMethod::ConversationClose,
        ProductMethod::ConversationArchive,
        ProductMethod::ConversationUnarchive,
        ProductMethod::ConversationRename,
        ProductMethod::ConversationDecisions,
        ProductMethod::ConversationPauseAutoPick,
        ProductMethod::DecisionExplain,
        ProductMethod::DecisionLog,
        ProductMethod::DecisionOverview,
        ProductMethod::DecisionHelperSettings,
        ProductMethod::DecisionSetHelper,
        ProductMethod::DecisionHelperQueue,
        ProductMethod::DecisionShowAnyway,
        ProductMethod::DecisionForgetNote,
        ProductMethod::ProjectRules,
        ProductMethod::RuleChange,
        ProductMethod::ConversationDelete,
        ProductMethod::ConversationReorder,
        ProductMethod::ArtifactRead,
        ProductMethod::ArtifactGet,
        ProductMethod::ArtifactVersions,
        ProductMethod::ArtifactLibrary,
        ProductMethod::ArtifactOpened,
        ProductMethod::ArtifactRevise,
        ProductMethod::ArtifactSave,
        ProductMethod::TabOpen,
        ProductMethod::RecordList,
        ProductMethod::RecordRead,
        ProductMethod::RecordWrite,
        ProductMethod::RecordDelete,
        ProductMethod::ReferenceOpen,
        ProductMethod::ArtifactComments,
        ProductMethod::ArtifactReplies,
        ProductMethod::ArtifactComment,
        ProductMethod::ArtifactReply,
        ProductMethod::ArtifactResolve,
        ProductMethod::AttachmentBegin,
        ProductMethod::AttachmentWrite,
        ProductMethod::AgentAccountList,
        ProductMethod::AgentAccountAdd,
        ProductMethod::AgentAccountRename,
        ProductMethod::AgentAccountSetDefault,
        ProductMethod::AgentAccountSetKey,
        ProductMethod::AgentAccountRemove,
        ProductMethod::AgentAccountSignInCommand,
        ProductMethod::AgentsList,
        ProductMethod::AgentsDescribe,
        ProductMethod::AgentsApplyLaunchSources,
        ProductMethod::AgentsSetLaunchSource,
        ProductMethod::AgentsSetNativeHooks,
        ProductMethod::AgentsFollow,
        ProductMethod::FollowsStop,
        ProductMethod::AgentsRuntimeStatus,
        ProductMethod::AgentsRecheckRuntimes,
        ProductMethod::AgentsSetExecutablePath,
        ProductMethod::AgentsSetEnabled,
        ProductMethod::ConversationSetApprovalMode,
        ProductMethod::ConversationSetUsageLimitAutoContinue,
        ProductMethod::ConversationCatalogueHead,
        ProductMethod::ConversationCatalogueManifest,
        ProductMethod::ConversationCatalogueResolve,
        ProductMethod::McpCallTool,
        ProductMethod::McpReadResource,
        ProductMethod::McpReleaseApp,
        ProductMethod::McpSendMessage,
        ProductMethod::McpUpdateModelContext,
        ProductMethod::McpServersList,
        ProductMethod::McpServersSave,
        ProductMethod::McpServersRemove,
        ProductMethod::McpServersInspect,
        ProductMethod::McpServersAuthorize,
        ProductMethod::McpServersRevoke,
        ProductMethod::AppsTrusted,
        ProductMethod::AppsUntrust,
        ProductMethod::AppsStarter,
        ProductMethod::AppsReview,
        ProductMethod::AppsInstall,
        ProductMethod::AppsUpdate,
        ProductMethod::AppsInstalled,
        ProductMethod::AppsRead,
        ProductMethod::AppsCatalogue,
        ProductMethod::AppsCatalogueRead,
        ProductMethod::AppsUninstall,
        ProductMethod::AppsApproveVersion,
        ProductMethod::AppsBlockSource,
        ProductMethod::AppsSetMounted,
        ProductMethod::AppsPermissions,
        ProductMethod::AppsSetPermission,
        ProductMethod::AppsIssueCredential,
        ProductMethod::AppsRevokeCredentials,
        ProductMethod::AppsStop,
        ProductMethod::AppsTransferBegin,
        ProductMethod::AppsTransferWrite,
        ProductMethod::AppsTransferRead,
        ProductMethod::PhoneEndpoint,
        ProductMethod::PhoneAuthorize,
        ProductMethod::PhoneStatus,
        ProductMethod::PairingCreate,
        ProductMethod::PairingPending,
        ProductMethod::PairingStatus,
        ProductMethod::PairingApprove,
        ProductMethod::PairingDeny,
        ProductMethod::PairingCancel,
        ProductMethod::PairingSetLinking,
        ProductMethod::PairingSetTunnel,
        ProductMethod::PairingTunnel,
        ProductMethod::GithubLiveEvents,
        ProductMethod::GithubStatus,
        ProductMethod::GithubConnect,
        ProductMethod::DevicesList,
        ProductMethod::GithubCancel,
        ProductMethod::GithubDisconnect,
        ProductMethod::GithubRepositories,
        ProductMethod::GithubFeed,
        ProductMethod::GithubComments,
        ProductMethod::GithubAddComment,
        ProductMethod::GithubReactComment,
        ProductMethod::GithubUnreactComment,
        ProductMethod::PeerEnroll,
        ProductMethod::PeerList,
        ProductMethod::PeerForget,
        ProductMethod::PeerRelay,
        ProductMethod::PeerFollow,
        ProductMethod::RemoteList,
        ProductMethod::RemoteAdd,
        ProductMethod::RemoteRemove,
        ProductMethod::RemoteCredential,
        ProductMethod::GrantsSubscribe,
        ProductMethod::GrantsPage,
        ProductMethod::GrantsUnsubscribe,
        ProductMethod::ConversationSubscribe,
        ProductMethod::ConversationSubscribeList,
        ProductMethod::ConversationUnsubscribe,
        ProductMethod::ConversationShare,
        ProductMethod::ConversationUnshare,
        ProductMethod::ConversationShares,
        ProductMethod::DirectoryShare,
        ProductMethod::DirectoryRevoke,
        ProductMethod::DirectoryGrants,
        ProductMethod::ConversationPermissionRules,
        ProductMethod::ConversationRevokePermissionRule,
        ProductMethod::WorkspacePublish,
        ProductMethod::WorkspaceAnswer,
        ProductMethod::WorkspaceRead,
        ProductMethod::WorkspaceArrange,
        ProductMethod::WorkspaceClosePane,
        ProductMethod::ChannelCreate,
        ProductMethod::OwnerTransfer,
        ProductMethod::OwnerChoices,
        ProductMethod::OwnerPeople,
        ProductMethod::ChannelList,
        ProductMethod::ChannelSetCoordinator,
        ProductMethod::ChannelSetDefaults,
        ProductMethod::ChannelSetHome,
        ProductMethod::ChannelFolderPack,
        ProductMethod::ChannelFolderRead,
        ProductMethod::ChannelIcon,
        ProductMethod::ChannelFolderSeed,
        ProductMethod::ReplyStyleRead,
        ProductMethod::ReplyStyleSet,
        ProductMethod::ConversationSubscribeEvents,
        ProductMethod::ConversationReadEarlier,
        ProductMethod::ConversationWhoami,
        ProductMethod::ConversationReadTranscript,
        ProductMethod::ConversationSearchTranscript,
        ProductMethod::ConversationReadAttachment,
        ProductMethod::ConversationPeek,
        ProductMethod::ConversationSetModel,
        ProductMethod::ConversationSwitchAgent,
        ProductMethod::ConversationStartFresh,
        ProductMethod::ConversationFork,
        ProductMethod::VaultStatus,
        ProductMethod::VaultSetup,
        ProductMethod::VaultUnlock,
        ProductMethod::VaultChangePassphrase,
        ProductMethod::VaultMakeRecoveryCode,
        ProductMethod::VaultConfirmRecoveryCode,
        ProductMethod::VaultUnlockWithRecoveryCode,
        ProductMethod::VaultLock,
        ProductMethod::BoatStatus,
        ProductMethod::BoatSave,
        ProductMethod::BoatSignIn,
        ProductMethod::BoatCancelSignIn,
        ProductMethod::BoatDisconnect,
        ProductMethod::Agent37Status,
        ProductMethod::Agent37Save,
        ProductMethod::Agent37Disconnect,
        ProductMethod::CloudRead,
        ProductMethod::CloudChoose,
        ProductMethod::PreviewOpen,
        ProductMethod::CloudAwsProfiles,
        ProductMethod::CloudAwsBegin,
        ProductMethod::CloudAwsRead,
        ProductMethod::CloudAwsPlan,
        ProductMethod::CloudAwsBack,
        ProductMethod::CloudAwsApprove,
        ProductMethod::CloudAwsRemove,
        ProductMethod::CloudAwsAgain,
        ProductMethod::CloudAwsClose,
        ProductMethod::CloudAwsGateway,
        ProductMethod::CloudBoxesList,
        ProductMethod::CloudBoxesCreate,
        ProductMethod::CloudBoxesEnsure,
        ProductMethod::CloudBoxesWake,
        ProductMethod::CloudBoxesSleep,
        ProductMethod::CloudBoxesRename,
        ProductMethod::CloudBoxesDelete,
        ProductMethod::ConversationWebhookCursor,
        ProductMethod::ConversationWebhookReset,
        ProductMethod::ConversationResetSandbox,
        ProductMethod::VoiceStatus,
        ProductMethod::VoiceSaveKey,
        ProductMethod::VoiceForgetKey,
        ProductMethod::VoiceStartCall,
        ProductMethod::VoiceRead,
        ProductMethod::VoiceRenewCall,
        ProductMethod::VoiceEndCall,
        ProductMethod::TerminalOpen,
        ProductMethod::TerminalList,
        ProductMethod::TerminalAttach,
        ProductMethod::TerminalFocus,
        ProductMethod::TerminalFit,
        ProductMethod::TerminalDetach,
        ProductMethod::TerminalInput,
        ProductMethod::TerminalHistory,
        ProductMethod::TerminalRead,
        ProductMethod::TerminalClose,
        ProductMethod::TerminalRename,
        ProductMethod::TerminalResumeSettings,
        ProductMethod::TerminalSetResumeSettings,
        ProductMethod::TerminalForgetSaved,
        ProductMethod::IssueCreate,
        ProductMethod::IssueList,
        ProductMethod::IssueRead,
        ProductMethod::IssueSlot,
        ProductMethod::IssueSlotCall,
        ProductMethod::IssueSlotClose,
        ProductMethod::IssueReadText,
        ProductMethod::IssueUpdate,
        ProductMethod::IssueSetStatus,
        ProductMethod::IssueHandOff,
        ProductMethod::IssueSetHelper,
        ProductMethod::IssueComment,
        ProductMethod::IssueLinkExternal,
        ProductMethod::ChangesRead,
        ProductMethod::ChangesFile,
        ProductMethod::ChangesGuideRead,
        ProductMethod::ChangesGuideSet,
        ProductMethod::IssueReadSource,
        ProductMethod::IssueSetSource,
        ProductMethod::IssueSync,
        ProductMethod::IssueReadGithub,
        ProductMethod::IssueFollow,
        ProductMethod::IssueChildren,
        ProductMethod::ShareGrant,
        ProductMethod::ShareRevoke,
        ProductMethod::ShareList,
        ProductMethod::ShareReceived,
        ProductMethod::ShareChats,
        ProductMethod::ShareCandidates,
        ProductMethod::OrgKeys,
        ProductMethod::OrgAttestGateway,
        ProductMethod::OrgAttestSession,
        ProductMethod::ShareOffer,
        ProductMethod::ShareOfferRevoke,
        ProductMethod::ShareOffers,
        ProductMethod::OrgLink,
        ProductMethod::OrgGatewayProof,
        ProductMethod::OrgUnlink,
        ProductMethod::EnterpriseStatus,
        ProductMethod::EnterpriseLeave,
        ProductMethod::EnterpriseInspectInvite,
        ProductMethod::EnterpriseJoin,
        ProductMethod::EnterpriseRepin,
        ProductMethod::EnterpriseInvites,
        ProductMethod::EnterprisePrepareAdmin,
        ProductMethod::EnterpriseInvite,
        ProductMethod::EnterpriseWithdrawInvite,
        ProductMethod::EnterpriseRemoveOrg,
        ProductMethod::EnterpriseSetPolicy,
        ProductMethod::EnterpriseSetIdentity,
        ProductMethod::EnterpriseAdminsSet,
        ProductMethod::EnterprisePersonRename,
        ProductMethod::EnterprisePersonSuspend,
        ProductMethod::EnterprisePersonRemove,
        ProductMethod::EnterprisePersonRestore,
        ProductMethod::EnterprisePeople,
        ProductMethod::OrgPolicyGet,
        ProductMethod::OrgPolicySet,
        ProductMethod::DirectorySearch,
        ProductMethod::DirectoryTeams,
        ProductMethod::OrgLinkStatus,
        ProductMethod::GuestRefresh,
        ProductMethod::GuestKey,
        ProductMethod::GuestDial,
        ProductMethod::GuestHangUp,
        ProductMethod::VisitorStatement,
        ProductMethod::BudgetList,
        ProductMethod::BudgetSet,
        ProductMethod::BudgetRemove,
        ProductMethod::ModelUsageList,
        ProductMethod::UsageSummary,
        ProductMethod::ModelAccountGet,
        ProductMethod::ModelAccountSetKey,
        ProductMethod::ModelAccountClearKey,
        ProductMethod::ProfileList,
        ProductMethod::ProfileSave,
        ProductMethod::ProfileRemove,
        ProductMethod::ProfileAttachConnector,
        ProductMethod::ProfileDetachConnector,
        ProductMethod::ConnectorList,
        ProductMethod::ConnectorCreate,
        ProductMethod::ConnectorRemove,
        ProductMethod::ConversationSetProfile,
        ProductMethod::ConnectorAuthorize,
        ProductMethod::ConnectorRevoke,
        ProductMethod::GithubAppRead,
        ProductMethod::GithubAppRegister,
        ProductMethod::NessaCloudStatus,
        ProductMethod::NessaCloudSignIn,
        ProductMethod::NessaCloudCancelSignIn,
        ProductMethod::NessaCloudDisconnect,
        ProductMethod::NessaCloudHooksList,
        ProductMethod::NessaCloudHooksCreate,
        ProductMethod::NessaCloudHooksSetSigningSecret,
        ProductMethod::NessaCloudHooksRevoke,
        ProductMethod::NessaCloudHooksDeadLetters,
        ProductMethod::NessaCloudHooksDismissDeadLetter,
        ProductMethod::ArtifactCreate,
        ProductMethod::ArtifactRename,
        ProductMethod::ArtifactMove,
        ProductMethod::ArtifactDelete,
        ProductMethod::ArtifactChats,
        ProductMethod::ArtifactLink,
        ProductMethod::ArtifactUnlink,
        ProductMethod::ArtifactFollow,
        ProductMethod::FolderList,
        ProductMethod::FolderCreate,
        ProductMethod::FolderRename,
        ProductMethod::FolderMove,
        ProductMethod::FolderDelete,
        ProductMethod::DocJoin,
        ProductMethod::DocKeep,
        ProductMethod::DocPersonKey,
        ProductMethod::DocPart,
        ProductMethod::DocChange,
        ProductMethod::DocPresence,
        ProductMethod::DocDone,
        ProductMethod::DocLeave,
        ProductMethod::PageList,
        ProductMethod::PageFind,
        ProductMethod::PageRead,
        ProductMethod::PageReleases,
        ProductMethod::PageSaves,
        ProductMethod::PageVisits,
        ProductMethod::PagePublish,
        ProductMethod::PageRestore,
        ProductMethod::PageRestoreSave,
        ProductMethod::PageSetAccess,
        ProductMethod::PageReplaceLink,
        ProductMethod::PageSetOptions,
        ProductMethod::PageSetLive,
        ProductMethod::PageSetServerUnlock,
        ProductMethod::PageTakeDown,
        ProductMethod::PageDelete,
        ProductMethod::PageInvite,
        ProductMethod::PageSetRole,
        ProductMethod::PageRemovePerson,
        ProductMethod::PagePublishDraft,
        ProductMethod::PageCloseDraft,
        ProductMethod::PagePeople,
        ProductMethod::PageCopy,
        ProductMethod::PageCheckOut,
        ProductMethod::PageStanding,
        ProductMethod::CopiesStatus,
        ProductMethod::CopiesSet,
        ProductMethod::CopiesSetArtifact,
        ProductMethod::CopiesComputers,
        ProductMethod::CopiesList,
        ProductMethod::CopiesFind,
        ProductMethod::CopiesRead,
        ProductMethod::AccountKeyStatus,
        ProductMethod::AccountKeyCreate,
        ProductMethod::AccountKeyRequestApproval,
        ProductMethod::AccountKeyConfirmRequest,
        ProductMethod::AccountKeyCancelRequest,
        ProductMethod::AccountKeyApprovals,
        ProductMethod::AccountKeyApprove,
        ProductMethod::AccountKeyDeny,
        ProductMethod::AccountKeyRecover,
        ProductMethod::AccountKeyDevices,
        ProductMethod::AccountKeyRemoveDevice,
        ProductMethod::AccountKeyReplaceCode,
        ProductMethod::AccountKeyAcceptReplaced,
        ProductMethod::AccountKeySetServerAccess,
        ProductMethod::AccountKeyUnlocks,
        ProductMethod::NessaCloudUsage,
        ProductMethod::ComputeAccounts,
        ProductMethod::ComputeConnect,
        ProductMethod::ComputeDisconnect,
        ProductMethod::ComputePrices,
        ProductMethod::ComputeOffers,
        ProductMethod::ComputeGroups,
        ProductMethod::ComputeGroup,
        ProductMethod::ComputeStart,
        ProductMethod::ComputeStop,
        ProductMethod::ComputeAddresses,
        ProductMethod::ComputeRun,
        ProductMethod::ComputeStartJob,
        ProductMethod::ComputeReadJob,
        ProductMethod::ComputeStopJob,
    ];

    /// The method a frame names, or `None` when the manifest has none by
    /// that name.
    pub fn parse(method: &str) -> Option<Self> {
        match method {
            "session.authenticate" => Some(ProductMethod::SessionAuthenticate),
            "auth.session" => Some(ProductMethod::AuthSession),
            "session.refresh" => Some(ProductMethod::SessionRefresh),
            "server.health" => Some(ProductMethod::ServerHealth),
            "server.reach" => Some(ProductMethod::ServerReach),
            "providers.closeIssue" => Some(ProductMethod::ProvidersCloseIssue),
            "providers.probe" => Some(ProductMethod::ProvidersProbe),
            "server.activity" => Some(ProductMethod::ServerActivity),
            "server.drain" => Some(ProductMethod::ServerDrain),
            "server.reopen" => Some(ProductMethod::ServerReopen),
            "credential.issue" => Some(ProductMethod::CredentialIssue),
            "credential.issueWindow" => Some(ProductMethod::CredentialIssueWindow),
            "credential.list" => Some(ProductMethod::CredentialList),
            "credential.revoke" => Some(ProductMethod::CredentialRevoke),
            "group.list" => Some(ProductMethod::GroupList),
            "group.members" => Some(ProductMethod::GroupMembers),
            "group.create" => Some(ProductMethod::GroupCreate),
            "person.rename" => Some(ProductMethod::PersonRename),
            "person.membership" => Some(ProductMethod::PersonMembership),
            "person.invite" => Some(ProductMethod::PersonInvite),
            "person.invites" => Some(ProductMethod::PersonInvites),
            "person.withdrawInvite" => Some(ProductMethod::PersonWithdrawInvite),
            "person.remove" => Some(ProductMethod::PersonRemove),
            "person.restore" => Some(ProductMethod::PersonRestore),
            "person.setRole" => Some(ProductMethod::PersonSetRole),
            "group.rename" => Some(ProductMethod::GroupRename),
            "group.move" => Some(ProductMethod::GroupMove),
            "group.delete" => Some(ProductMethod::GroupDelete),
            "group.addMember" => Some(ProductMethod::GroupAddMember),
            "group.removeMember" => Some(ProductMethod::GroupRemoveMember),
            "browser.loginCode" => Some(ProductMethod::BrowserLoginCode),
            "conversation.create" => Some(ProductMethod::ConversationCreate),
            "conversation.read" => Some(ProductMethod::ConversationRead),
            "conversation.recordsHead" => Some(ProductMethod::ConversationRecordsHead),
            "conversation.recordsPage" => Some(ProductMethod::ConversationRecordsPage),
            "conversation.list" => Some(ProductMethod::ConversationList),
            "conversation.observe" => Some(ProductMethod::ConversationObserve),
            "conversation.send" => Some(ProductMethod::ConversationSend),
            "conversation.steer" => Some(ProductMethod::ConversationSteer),
            "conversation.remove" => Some(ProductMethod::ConversationRemove),
            "conversation.stop" => Some(ProductMethod::ConversationStop),
            "conversation.receipt" => Some(ProductMethod::ConversationReceipt),
            "conversation.message" => Some(ProductMethod::ConversationMessage),
            "conversation.messageStatus" => Some(ProductMethod::ConversationMessageStatus),
            "conversation.answer" => Some(ProductMethod::ConversationAnswer),
            "conversation.permissionReview" => Some(ProductMethod::ConversationPermissionReview),
            "conversation.questionReview" => Some(ProductMethod::ConversationQuestionReview),
            "conversation.answerQuestion" => Some(ProductMethod::ConversationAnswerQuestion),
            "conversation.cancel" => Some(ProductMethod::ConversationCancel),
            "conversation.close" => Some(ProductMethod::ConversationClose),
            "conversation.archive" => Some(ProductMethod::ConversationArchive),
            "conversation.unarchive" => Some(ProductMethod::ConversationUnarchive),
            "conversation.rename" => Some(ProductMethod::ConversationRename),
            "conversation.decisions" => Some(ProductMethod::ConversationDecisions),
            "conversation.pauseAutoPick" => Some(ProductMethod::ConversationPauseAutoPick),
            "decision.explain" => Some(ProductMethod::DecisionExplain),
            "decision.log" => Some(ProductMethod::DecisionLog),
            "decision.overview" => Some(ProductMethod::DecisionOverview),
            "decision.helperSettings" => Some(ProductMethod::DecisionHelperSettings),
            "decision.setHelper" => Some(ProductMethod::DecisionSetHelper),
            "decision.helperQueue" => Some(ProductMethod::DecisionHelperQueue),
            "decision.showAnyway" => Some(ProductMethod::DecisionShowAnyway),
            "decision.forgetNote" => Some(ProductMethod::DecisionForgetNote),
            "project.rules" => Some(ProductMethod::ProjectRules),
            "rule.change" => Some(ProductMethod::RuleChange),
            "conversation.delete" => Some(ProductMethod::ConversationDelete),
            "conversation.reorder" => Some(ProductMethod::ConversationReorder),
            "artifact.read" => Some(ProductMethod::ArtifactRead),
            "artifact.get" => Some(ProductMethod::ArtifactGet),
            "artifact.versions" => Some(ProductMethod::ArtifactVersions),
            "artifact.library" => Some(ProductMethod::ArtifactLibrary),
            "artifact.opened" => Some(ProductMethod::ArtifactOpened),
            "artifact.revise" => Some(ProductMethod::ArtifactRevise),
            "artifact.save" => Some(ProductMethod::ArtifactSave),
            "tab.open" => Some(ProductMethod::TabOpen),
            "record.list" => Some(ProductMethod::RecordList),
            "record.read" => Some(ProductMethod::RecordRead),
            "record.write" => Some(ProductMethod::RecordWrite),
            "record.delete" => Some(ProductMethod::RecordDelete),
            "reference.open" => Some(ProductMethod::ReferenceOpen),
            "artifact.comments" => Some(ProductMethod::ArtifactComments),
            "artifact.replies" => Some(ProductMethod::ArtifactReplies),
            "artifact.comment" => Some(ProductMethod::ArtifactComment),
            "artifact.reply" => Some(ProductMethod::ArtifactReply),
            "artifact.resolve" => Some(ProductMethod::ArtifactResolve),
            "attachment.begin" => Some(ProductMethod::AttachmentBegin),
            "attachment.write" => Some(ProductMethod::AttachmentWrite),
            "agentAccount.list" => Some(ProductMethod::AgentAccountList),
            "agentAccount.add" => Some(ProductMethod::AgentAccountAdd),
            "agentAccount.rename" => Some(ProductMethod::AgentAccountRename),
            "agentAccount.setDefault" => Some(ProductMethod::AgentAccountSetDefault),
            "agentAccount.setKey" => Some(ProductMethod::AgentAccountSetKey),
            "agentAccount.remove" => Some(ProductMethod::AgentAccountRemove),
            "agentAccount.signInCommand" => Some(ProductMethod::AgentAccountSignInCommand),
            "agents.list" => Some(ProductMethod::AgentsList),
            "agents.describe" => Some(ProductMethod::AgentsDescribe),
            "agents.applyLaunchSources" => Some(ProductMethod::AgentsApplyLaunchSources),
            "agents.setLaunchSource" => Some(ProductMethod::AgentsSetLaunchSource),
            "agents.setNativeHooks" => Some(ProductMethod::AgentsSetNativeHooks),
            "agents.follow" => Some(ProductMethod::AgentsFollow),
            "follows.stop" => Some(ProductMethod::FollowsStop),
            "agents.runtimeStatus" => Some(ProductMethod::AgentsRuntimeStatus),
            "agents.recheckRuntimes" => Some(ProductMethod::AgentsRecheckRuntimes),
            "agents.setExecutablePath" => Some(ProductMethod::AgentsSetExecutablePath),
            "agents.setEnabled" => Some(ProductMethod::AgentsSetEnabled),
            "conversation.setApprovalMode" => Some(ProductMethod::ConversationSetApprovalMode),
            "conversation.setUsageLimitAutoContinue" => {
                Some(ProductMethod::ConversationSetUsageLimitAutoContinue)
            }
            "conversation.catalogueHead" => Some(ProductMethod::ConversationCatalogueHead),
            "conversation.catalogueManifest" => Some(ProductMethod::ConversationCatalogueManifest),
            "conversation.catalogueResolve" => Some(ProductMethod::ConversationCatalogueResolve),
            "mcp.callTool" => Some(ProductMethod::McpCallTool),
            "mcp.readResource" => Some(ProductMethod::McpReadResource),
            "mcp.releaseApp" => Some(ProductMethod::McpReleaseApp),
            "mcp.sendMessage" => Some(ProductMethod::McpSendMessage),
            "mcp.updateModelContext" => Some(ProductMethod::McpUpdateModelContext),
            "mcpServers.list" => Some(ProductMethod::McpServersList),
            "mcpServers.save" => Some(ProductMethod::McpServersSave),
            "mcpServers.remove" => Some(ProductMethod::McpServersRemove),
            "mcpServers.inspect" => Some(ProductMethod::McpServersInspect),
            "mcpServers.authorize" => Some(ProductMethod::McpServersAuthorize),
            "mcpServers.revoke" => Some(ProductMethod::McpServersRevoke),
            "apps.trusted" => Some(ProductMethod::AppsTrusted),
            "apps.untrust" => Some(ProductMethod::AppsUntrust),
            "apps.starter" => Some(ProductMethod::AppsStarter),
            "apps.review" => Some(ProductMethod::AppsReview),
            "apps.install" => Some(ProductMethod::AppsInstall),
            "apps.update" => Some(ProductMethod::AppsUpdate),
            "apps.installed" => Some(ProductMethod::AppsInstalled),
            "apps.read" => Some(ProductMethod::AppsRead),
            "apps.catalogue" => Some(ProductMethod::AppsCatalogue),
            "apps.catalogueRead" => Some(ProductMethod::AppsCatalogueRead),
            "apps.uninstall" => Some(ProductMethod::AppsUninstall),
            "apps.approveVersion" => Some(ProductMethod::AppsApproveVersion),
            "apps.blockSource" => Some(ProductMethod::AppsBlockSource),
            "apps.setMounted" => Some(ProductMethod::AppsSetMounted),
            "apps.permissions" => Some(ProductMethod::AppsPermissions),
            "apps.setPermission" => Some(ProductMethod::AppsSetPermission),
            "apps.issueCredential" => Some(ProductMethod::AppsIssueCredential),
            "apps.revokeCredentials" => Some(ProductMethod::AppsRevokeCredentials),
            "apps.stop" => Some(ProductMethod::AppsStop),
            "apps.transferBegin" => Some(ProductMethod::AppsTransferBegin),
            "apps.transferWrite" => Some(ProductMethod::AppsTransferWrite),
            "apps.transferRead" => Some(ProductMethod::AppsTransferRead),
            "phone.endpoint" => Some(ProductMethod::PhoneEndpoint),
            "phone.authorize" => Some(ProductMethod::PhoneAuthorize),
            "phone.status" => Some(ProductMethod::PhoneStatus),
            "pairing.create" => Some(ProductMethod::PairingCreate),
            "pairing.pending" => Some(ProductMethod::PairingPending),
            "pairing.status" => Some(ProductMethod::PairingStatus),
            "pairing.approve" => Some(ProductMethod::PairingApprove),
            "pairing.deny" => Some(ProductMethod::PairingDeny),
            "pairing.cancel" => Some(ProductMethod::PairingCancel),
            "pairing.setLinking" => Some(ProductMethod::PairingSetLinking),
            "pairing.setTunnel" => Some(ProductMethod::PairingSetTunnel),
            "pairing.tunnel" => Some(ProductMethod::PairingTunnel),
            "github.liveEvents" => Some(ProductMethod::GithubLiveEvents),
            "github.status" => Some(ProductMethod::GithubStatus),
            "github.connect" => Some(ProductMethod::GithubConnect),
            "devices.list" => Some(ProductMethod::DevicesList),
            "github.cancel" => Some(ProductMethod::GithubCancel),
            "github.disconnect" => Some(ProductMethod::GithubDisconnect),
            "github.repositories" => Some(ProductMethod::GithubRepositories),
            "github.feed" => Some(ProductMethod::GithubFeed),
            "github.comments" => Some(ProductMethod::GithubComments),
            "github.addComment" => Some(ProductMethod::GithubAddComment),
            "github.reactComment" => Some(ProductMethod::GithubReactComment),
            "github.unreactComment" => Some(ProductMethod::GithubUnreactComment),
            "peer.enroll" => Some(ProductMethod::PeerEnroll),
            "peer.list" => Some(ProductMethod::PeerList),
            "peer.forget" => Some(ProductMethod::PeerForget),
            "peer.relay" => Some(ProductMethod::PeerRelay),
            "peer.follow" => Some(ProductMethod::PeerFollow),
            "remote.list" => Some(ProductMethod::RemoteList),
            "remote.add" => Some(ProductMethod::RemoteAdd),
            "remote.remove" => Some(ProductMethod::RemoteRemove),
            "remote.credential" => Some(ProductMethod::RemoteCredential),
            "grants.subscribe" => Some(ProductMethod::GrantsSubscribe),
            "grants.page" => Some(ProductMethod::GrantsPage),
            "grants.unsubscribe" => Some(ProductMethod::GrantsUnsubscribe),
            "conversation.subscribe" => Some(ProductMethod::ConversationSubscribe),
            "conversation.subscribeList" => Some(ProductMethod::ConversationSubscribeList),
            "conversation.unsubscribe" => Some(ProductMethod::ConversationUnsubscribe),
            "conversation.share" => Some(ProductMethod::ConversationShare),
            "conversation.unshare" => Some(ProductMethod::ConversationUnshare),
            "conversation.shares" => Some(ProductMethod::ConversationShares),
            "directory.share" => Some(ProductMethod::DirectoryShare),
            "directory.revoke" => Some(ProductMethod::DirectoryRevoke),
            "directory.grants" => Some(ProductMethod::DirectoryGrants),
            "conversation.permissionRules" => Some(ProductMethod::ConversationPermissionRules),
            "conversation.revokePermissionRule" => {
                Some(ProductMethod::ConversationRevokePermissionRule)
            }
            "workspace.publish" => Some(ProductMethod::WorkspacePublish),
            "workspace.answer" => Some(ProductMethod::WorkspaceAnswer),
            "workspace.read" => Some(ProductMethod::WorkspaceRead),
            "workspace.arrange" => Some(ProductMethod::WorkspaceArrange),
            "workspace.closePane" => Some(ProductMethod::WorkspaceClosePane),
            "channel.create" => Some(ProductMethod::ChannelCreate),
            "owner.transfer" => Some(ProductMethod::OwnerTransfer),
            "owner.choices" => Some(ProductMethod::OwnerChoices),
            "owner.people" => Some(ProductMethod::OwnerPeople),
            "channel.list" => Some(ProductMethod::ChannelList),
            "channel.setCoordinator" => Some(ProductMethod::ChannelSetCoordinator),
            "channel.setDefaults" => Some(ProductMethod::ChannelSetDefaults),
            "channel.setHome" => Some(ProductMethod::ChannelSetHome),
            "channel.folderPack" => Some(ProductMethod::ChannelFolderPack),
            "channel.folderRead" => Some(ProductMethod::ChannelFolderRead),
            "channel.icon" => Some(ProductMethod::ChannelIcon),
            "channel.folderSeed" => Some(ProductMethod::ChannelFolderSeed),
            "replyStyle.read" => Some(ProductMethod::ReplyStyleRead),
            "replyStyle.set" => Some(ProductMethod::ReplyStyleSet),
            "conversation.subscribeEvents" => Some(ProductMethod::ConversationSubscribeEvents),
            "conversation.readEarlier" => Some(ProductMethod::ConversationReadEarlier),
            "conversation.whoami" => Some(ProductMethod::ConversationWhoami),
            "conversation.readTranscript" => Some(ProductMethod::ConversationReadTranscript),
            "conversation.searchTranscript" => Some(ProductMethod::ConversationSearchTranscript),
            "conversation.readAttachment" => Some(ProductMethod::ConversationReadAttachment),
            "conversation.peek" => Some(ProductMethod::ConversationPeek),
            "conversation.setModel" => Some(ProductMethod::ConversationSetModel),
            "conversation.switchAgent" => Some(ProductMethod::ConversationSwitchAgent),
            "conversation.startFresh" => Some(ProductMethod::ConversationStartFresh),
            "conversation.fork" => Some(ProductMethod::ConversationFork),
            "vault.status" => Some(ProductMethod::VaultStatus),
            "vault.setup" => Some(ProductMethod::VaultSetup),
            "vault.unlock" => Some(ProductMethod::VaultUnlock),
            "vault.changePassphrase" => Some(ProductMethod::VaultChangePassphrase),
            "vault.makeRecoveryCode" => Some(ProductMethod::VaultMakeRecoveryCode),
            "vault.confirmRecoveryCode" => Some(ProductMethod::VaultConfirmRecoveryCode),
            "vault.unlockWithRecoveryCode" => Some(ProductMethod::VaultUnlockWithRecoveryCode),
            "vault.lock" => Some(ProductMethod::VaultLock),
            "boat.status" => Some(ProductMethod::BoatStatus),
            "boat.save" => Some(ProductMethod::BoatSave),
            "boat.signIn" => Some(ProductMethod::BoatSignIn),
            "boat.cancelSignIn" => Some(ProductMethod::BoatCancelSignIn),
            "boat.disconnect" => Some(ProductMethod::BoatDisconnect),
            "agent37.status" => Some(ProductMethod::Agent37Status),
            "agent37.save" => Some(ProductMethod::Agent37Save),
            "agent37.disconnect" => Some(ProductMethod::Agent37Disconnect),
            "cloud.read" => Some(ProductMethod::CloudRead),
            "cloud.choose" => Some(ProductMethod::CloudChoose),
            "preview.open" => Some(ProductMethod::PreviewOpen),
            "cloud.aws.profiles" => Some(ProductMethod::CloudAwsProfiles),
            "cloud.aws.begin" => Some(ProductMethod::CloudAwsBegin),
            "cloud.aws.read" => Some(ProductMethod::CloudAwsRead),
            "cloud.aws.plan" => Some(ProductMethod::CloudAwsPlan),
            "cloud.aws.back" => Some(ProductMethod::CloudAwsBack),
            "cloud.aws.approve" => Some(ProductMethod::CloudAwsApprove),
            "cloud.aws.remove" => Some(ProductMethod::CloudAwsRemove),
            "cloud.aws.again" => Some(ProductMethod::CloudAwsAgain),
            "cloud.aws.close" => Some(ProductMethod::CloudAwsClose),
            "cloud.aws.gateway" => Some(ProductMethod::CloudAwsGateway),
            "cloud.boxes.list" => Some(ProductMethod::CloudBoxesList),
            "cloud.boxes.create" => Some(ProductMethod::CloudBoxesCreate),
            "cloud.boxes.ensure" => Some(ProductMethod::CloudBoxesEnsure),
            "cloud.boxes.wake" => Some(ProductMethod::CloudBoxesWake),
            "cloud.boxes.sleep" => Some(ProductMethod::CloudBoxesSleep),
            "cloud.boxes.rename" => Some(ProductMethod::CloudBoxesRename),
            "cloud.boxes.delete" => Some(ProductMethod::CloudBoxesDelete),
            "conversation.webhook.cursor" => Some(ProductMethod::ConversationWebhookCursor),
            "conversation.webhook.reset" => Some(ProductMethod::ConversationWebhookReset),
            "conversation.resetSandbox" => Some(ProductMethod::ConversationResetSandbox),
            "voice.status" => Some(ProductMethod::VoiceStatus),
            "voice.saveKey" => Some(ProductMethod::VoiceSaveKey),
            "voice.forgetKey" => Some(ProductMethod::VoiceForgetKey),
            "voice.startCall" => Some(ProductMethod::VoiceStartCall),
            "voice.read" => Some(ProductMethod::VoiceRead),
            "voice.renewCall" => Some(ProductMethod::VoiceRenewCall),
            "voice.endCall" => Some(ProductMethod::VoiceEndCall),
            "terminal.open" => Some(ProductMethod::TerminalOpen),
            "terminal.list" => Some(ProductMethod::TerminalList),
            "terminal.attach" => Some(ProductMethod::TerminalAttach),
            "terminal.focus" => Some(ProductMethod::TerminalFocus),
            "terminal.fit" => Some(ProductMethod::TerminalFit),
            "terminal.detach" => Some(ProductMethod::TerminalDetach),
            "terminal.input" => Some(ProductMethod::TerminalInput),
            "terminal.history" => Some(ProductMethod::TerminalHistory),
            "terminal.read" => Some(ProductMethod::TerminalRead),
            "terminal.close" => Some(ProductMethod::TerminalClose),
            "terminal.rename" => Some(ProductMethod::TerminalRename),
            "terminal.resumeSettings" => Some(ProductMethod::TerminalResumeSettings),
            "terminal.setResumeSettings" => Some(ProductMethod::TerminalSetResumeSettings),
            "terminal.forgetSaved" => Some(ProductMethod::TerminalForgetSaved),
            "issue.create" => Some(ProductMethod::IssueCreate),
            "issue.list" => Some(ProductMethod::IssueList),
            "issue.read" => Some(ProductMethod::IssueRead),
            "issue.slot" => Some(ProductMethod::IssueSlot),
            "issue.slotCall" => Some(ProductMethod::IssueSlotCall),
            "issue.slotClose" => Some(ProductMethod::IssueSlotClose),
            "issue.readText" => Some(ProductMethod::IssueReadText),
            "issue.update" => Some(ProductMethod::IssueUpdate),
            "issue.setStatus" => Some(ProductMethod::IssueSetStatus),
            "issue.handOff" => Some(ProductMethod::IssueHandOff),
            "issue.setHelper" => Some(ProductMethod::IssueSetHelper),
            "issue.comment" => Some(ProductMethod::IssueComment),
            "issue.linkExternal" => Some(ProductMethod::IssueLinkExternal),
            "changes.read" => Some(ProductMethod::ChangesRead),
            "changes.file" => Some(ProductMethod::ChangesFile),
            "changes.guide.read" => Some(ProductMethod::ChangesGuideRead),
            "changes.guide.set" => Some(ProductMethod::ChangesGuideSet),
            "issue.readSource" => Some(ProductMethod::IssueReadSource),
            "issue.setSource" => Some(ProductMethod::IssueSetSource),
            "issue.sync" => Some(ProductMethod::IssueSync),
            "issue.readGithub" => Some(ProductMethod::IssueReadGithub),
            "issue.follow" => Some(ProductMethod::IssueFollow),
            "issue.children" => Some(ProductMethod::IssueChildren),
            "share.grant" => Some(ProductMethod::ShareGrant),
            "share.revoke" => Some(ProductMethod::ShareRevoke),
            "share.list" => Some(ProductMethod::ShareList),
            "share.received" => Some(ProductMethod::ShareReceived),
            "share.chats" => Some(ProductMethod::ShareChats),
            "share.candidates" => Some(ProductMethod::ShareCandidates),
            "org.keys" => Some(ProductMethod::OrgKeys),
            "org.attestGateway" => Some(ProductMethod::OrgAttestGateway),
            "org.attestSession" => Some(ProductMethod::OrgAttestSession),
            "share.offer" => Some(ProductMethod::ShareOffer),
            "share.offerRevoke" => Some(ProductMethod::ShareOfferRevoke),
            "share.offers" => Some(ProductMethod::ShareOffers),
            "org.link" => Some(ProductMethod::OrgLink),
            "org.gatewayProof" => Some(ProductMethod::OrgGatewayProof),
            "org.unlink" => Some(ProductMethod::OrgUnlink),
            "enterprise.status" => Some(ProductMethod::EnterpriseStatus),
            "enterprise.leave" => Some(ProductMethod::EnterpriseLeave),
            "enterprise.inspectInvite" => Some(ProductMethod::EnterpriseInspectInvite),
            "enterprise.join" => Some(ProductMethod::EnterpriseJoin),
            "enterprise.repin" => Some(ProductMethod::EnterpriseRepin),
            "enterprise.invites" => Some(ProductMethod::EnterpriseInvites),
            "enterprise.prepareAdmin" => Some(ProductMethod::EnterprisePrepareAdmin),
            "enterprise.invite" => Some(ProductMethod::EnterpriseInvite),
            "enterprise.withdrawInvite" => Some(ProductMethod::EnterpriseWithdrawInvite),
            "enterprise.removeOrg" => Some(ProductMethod::EnterpriseRemoveOrg),
            "enterprise.setPolicy" => Some(ProductMethod::EnterpriseSetPolicy),
            "enterprise.setIdentity" => Some(ProductMethod::EnterpriseSetIdentity),
            "enterprise.admins.set" => Some(ProductMethod::EnterpriseAdminsSet),
            "enterprise.person.rename" => Some(ProductMethod::EnterprisePersonRename),
            "enterprise.person.suspend" => Some(ProductMethod::EnterprisePersonSuspend),
            "enterprise.person.remove" => Some(ProductMethod::EnterprisePersonRemove),
            "enterprise.person.restore" => Some(ProductMethod::EnterprisePersonRestore),
            "enterprise.people" => Some(ProductMethod::EnterprisePeople),
            "org.policy.get" => Some(ProductMethod::OrgPolicyGet),
            "org.policy.set" => Some(ProductMethod::OrgPolicySet),
            "directory.search" => Some(ProductMethod::DirectorySearch),
            "directory.teams" => Some(ProductMethod::DirectoryTeams),
            "org.linkStatus" => Some(ProductMethod::OrgLinkStatus),
            "guest.refresh" => Some(ProductMethod::GuestRefresh),
            "guest.key" => Some(ProductMethod::GuestKey),
            "guest.dial" => Some(ProductMethod::GuestDial),
            "guest.hangUp" => Some(ProductMethod::GuestHangUp),
            "visitor.statement" => Some(ProductMethod::VisitorStatement),
            "budget.list" => Some(ProductMethod::BudgetList),
            "budget.set" => Some(ProductMethod::BudgetSet),
            "budget.remove" => Some(ProductMethod::BudgetRemove),
            "modelUsage.list" => Some(ProductMethod::ModelUsageList),
            "usage.summary" => Some(ProductMethod::UsageSummary),
            "modelAccount.get" => Some(ProductMethod::ModelAccountGet),
            "modelAccount.setKey" => Some(ProductMethod::ModelAccountSetKey),
            "modelAccount.clearKey" => Some(ProductMethod::ModelAccountClearKey),
            "profile.list" => Some(ProductMethod::ProfileList),
            "profile.save" => Some(ProductMethod::ProfileSave),
            "profile.remove" => Some(ProductMethod::ProfileRemove),
            "profile.attachConnector" => Some(ProductMethod::ProfileAttachConnector),
            "profile.detachConnector" => Some(ProductMethod::ProfileDetachConnector),
            "connector.list" => Some(ProductMethod::ConnectorList),
            "connector.create" => Some(ProductMethod::ConnectorCreate),
            "connector.remove" => Some(ProductMethod::ConnectorRemove),
            "conversation.setProfile" => Some(ProductMethod::ConversationSetProfile),
            "connector.authorize" => Some(ProductMethod::ConnectorAuthorize),
            "connector.revoke" => Some(ProductMethod::ConnectorRevoke),
            "githubApp.read" => Some(ProductMethod::GithubAppRead),
            "githubApp.register" => Some(ProductMethod::GithubAppRegister),
            "nessaCloud.status" => Some(ProductMethod::NessaCloudStatus),
            "nessaCloud.signIn" => Some(ProductMethod::NessaCloudSignIn),
            "nessaCloud.cancelSignIn" => Some(ProductMethod::NessaCloudCancelSignIn),
            "nessaCloud.disconnect" => Some(ProductMethod::NessaCloudDisconnect),
            "nessaCloudHooks.list" => Some(ProductMethod::NessaCloudHooksList),
            "nessaCloudHooks.create" => Some(ProductMethod::NessaCloudHooksCreate),
            "nessaCloudHooks.setSigningSecret" => {
                Some(ProductMethod::NessaCloudHooksSetSigningSecret)
            }
            "nessaCloudHooks.revoke" => Some(ProductMethod::NessaCloudHooksRevoke),
            "nessaCloudHooks.deadLetters" => Some(ProductMethod::NessaCloudHooksDeadLetters),
            "nessaCloudHooks.dismissDeadLetter" => {
                Some(ProductMethod::NessaCloudHooksDismissDeadLetter)
            }
            "artifact.create" => Some(ProductMethod::ArtifactCreate),
            "artifact.rename" => Some(ProductMethod::ArtifactRename),
            "artifact.move" => Some(ProductMethod::ArtifactMove),
            "artifact.delete" => Some(ProductMethod::ArtifactDelete),
            "artifact.chats" => Some(ProductMethod::ArtifactChats),
            "artifact.link" => Some(ProductMethod::ArtifactLink),
            "artifact.unlink" => Some(ProductMethod::ArtifactUnlink),
            "artifact.follow" => Some(ProductMethod::ArtifactFollow),
            "folder.list" => Some(ProductMethod::FolderList),
            "folder.create" => Some(ProductMethod::FolderCreate),
            "folder.rename" => Some(ProductMethod::FolderRename),
            "folder.move" => Some(ProductMethod::FolderMove),
            "folder.delete" => Some(ProductMethod::FolderDelete),
            "doc.join" => Some(ProductMethod::DocJoin),
            "doc.keep" => Some(ProductMethod::DocKeep),
            "doc.personKey" => Some(ProductMethod::DocPersonKey),
            "doc.part" => Some(ProductMethod::DocPart),
            "doc.change" => Some(ProductMethod::DocChange),
            "doc.presence" => Some(ProductMethod::DocPresence),
            "doc.done" => Some(ProductMethod::DocDone),
            "doc.leave" => Some(ProductMethod::DocLeave),
            "page.list" => Some(ProductMethod::PageList),
            "page.find" => Some(ProductMethod::PageFind),
            "page.read" => Some(ProductMethod::PageRead),
            "page.releases" => Some(ProductMethod::PageReleases),
            "page.saves" => Some(ProductMethod::PageSaves),
            "page.visits" => Some(ProductMethod::PageVisits),
            "page.publish" => Some(ProductMethod::PagePublish),
            "page.restore" => Some(ProductMethod::PageRestore),
            "page.restoreSave" => Some(ProductMethod::PageRestoreSave),
            "page.setAccess" => Some(ProductMethod::PageSetAccess),
            "page.replaceLink" => Some(ProductMethod::PageReplaceLink),
            "page.setOptions" => Some(ProductMethod::PageSetOptions),
            "page.setLive" => Some(ProductMethod::PageSetLive),
            "page.setServerUnlock" => Some(ProductMethod::PageSetServerUnlock),
            "page.takeDown" => Some(ProductMethod::PageTakeDown),
            "page.delete" => Some(ProductMethod::PageDelete),
            "page.invite" => Some(ProductMethod::PageInvite),
            "page.setRole" => Some(ProductMethod::PageSetRole),
            "page.removePerson" => Some(ProductMethod::PageRemovePerson),
            "page.publishDraft" => Some(ProductMethod::PagePublishDraft),
            "page.closeDraft" => Some(ProductMethod::PageCloseDraft),
            "page.people" => Some(ProductMethod::PagePeople),
            "page.copy" => Some(ProductMethod::PageCopy),
            "page.checkOut" => Some(ProductMethod::PageCheckOut),
            "page.standing" => Some(ProductMethod::PageStanding),
            "copies.status" => Some(ProductMethod::CopiesStatus),
            "copies.set" => Some(ProductMethod::CopiesSet),
            "copies.setArtifact" => Some(ProductMethod::CopiesSetArtifact),
            "copies.computers" => Some(ProductMethod::CopiesComputers),
            "copies.list" => Some(ProductMethod::CopiesList),
            "copies.find" => Some(ProductMethod::CopiesFind),
            "copies.read" => Some(ProductMethod::CopiesRead),
            "accountKey.status" => Some(ProductMethod::AccountKeyStatus),
            "accountKey.create" => Some(ProductMethod::AccountKeyCreate),
            "accountKey.requestApproval" => Some(ProductMethod::AccountKeyRequestApproval),
            "accountKey.confirmRequest" => Some(ProductMethod::AccountKeyConfirmRequest),
            "accountKey.cancelRequest" => Some(ProductMethod::AccountKeyCancelRequest),
            "accountKey.approvals" => Some(ProductMethod::AccountKeyApprovals),
            "accountKey.approve" => Some(ProductMethod::AccountKeyApprove),
            "accountKey.deny" => Some(ProductMethod::AccountKeyDeny),
            "accountKey.recover" => Some(ProductMethod::AccountKeyRecover),
            "accountKey.devices" => Some(ProductMethod::AccountKeyDevices),
            "accountKey.removeDevice" => Some(ProductMethod::AccountKeyRemoveDevice),
            "accountKey.replaceCode" => Some(ProductMethod::AccountKeyReplaceCode),
            "accountKey.acceptReplaced" => Some(ProductMethod::AccountKeyAcceptReplaced),
            "accountKey.setServerAccess" => Some(ProductMethod::AccountKeySetServerAccess),
            "accountKey.unlocks" => Some(ProductMethod::AccountKeyUnlocks),
            "nessaCloud.usage" => Some(ProductMethod::NessaCloudUsage),
            "compute.accounts" => Some(ProductMethod::ComputeAccounts),
            "compute.connect" => Some(ProductMethod::ComputeConnect),
            "compute.disconnect" => Some(ProductMethod::ComputeDisconnect),
            "compute.prices" => Some(ProductMethod::ComputePrices),
            "compute.offers" => Some(ProductMethod::ComputeOffers),
            "compute.groups" => Some(ProductMethod::ComputeGroups),
            "compute.group" => Some(ProductMethod::ComputeGroup),
            "compute.start" => Some(ProductMethod::ComputeStart),
            "compute.stop" => Some(ProductMethod::ComputeStop),
            "compute.addresses" => Some(ProductMethod::ComputeAddresses),
            "compute.run" => Some(ProductMethod::ComputeRun),
            "compute.startJob" => Some(ProductMethod::ComputeStartJob),
            "compute.readJob" => Some(ProductMethod::ComputeReadJob),
            "compute.stopJob" => Some(ProductMethod::ComputeStopJob),
            _ => None,
        }
    }

    /// The method's wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProductMethod::SessionAuthenticate => "session.authenticate",
            ProductMethod::AuthSession => "auth.session",
            ProductMethod::SessionRefresh => "session.refresh",
            ProductMethod::ServerHealth => "server.health",
            ProductMethod::ServerReach => "server.reach",
            ProductMethod::ProvidersCloseIssue => "providers.closeIssue",
            ProductMethod::ProvidersProbe => "providers.probe",
            ProductMethod::ServerActivity => "server.activity",
            ProductMethod::ServerDrain => "server.drain",
            ProductMethod::ServerReopen => "server.reopen",
            ProductMethod::CredentialIssue => "credential.issue",
            ProductMethod::CredentialIssueWindow => "credential.issueWindow",
            ProductMethod::CredentialList => "credential.list",
            ProductMethod::CredentialRevoke => "credential.revoke",
            ProductMethod::GroupList => "group.list",
            ProductMethod::GroupMembers => "group.members",
            ProductMethod::GroupCreate => "group.create",
            ProductMethod::PersonRename => "person.rename",
            ProductMethod::PersonMembership => "person.membership",
            ProductMethod::PersonInvite => "person.invite",
            ProductMethod::PersonInvites => "person.invites",
            ProductMethod::PersonWithdrawInvite => "person.withdrawInvite",
            ProductMethod::PersonRemove => "person.remove",
            ProductMethod::PersonRestore => "person.restore",
            ProductMethod::PersonSetRole => "person.setRole",
            ProductMethod::GroupRename => "group.rename",
            ProductMethod::GroupMove => "group.move",
            ProductMethod::GroupDelete => "group.delete",
            ProductMethod::GroupAddMember => "group.addMember",
            ProductMethod::GroupRemoveMember => "group.removeMember",
            ProductMethod::BrowserLoginCode => "browser.loginCode",
            ProductMethod::ConversationCreate => "conversation.create",
            ProductMethod::ConversationRead => "conversation.read",
            ProductMethod::ConversationRecordsHead => "conversation.recordsHead",
            ProductMethod::ConversationRecordsPage => "conversation.recordsPage",
            ProductMethod::ConversationList => "conversation.list",
            ProductMethod::ConversationObserve => "conversation.observe",
            ProductMethod::ConversationSend => "conversation.send",
            ProductMethod::ConversationSteer => "conversation.steer",
            ProductMethod::ConversationRemove => "conversation.remove",
            ProductMethod::ConversationStop => "conversation.stop",
            ProductMethod::ConversationReceipt => "conversation.receipt",
            ProductMethod::ConversationMessage => "conversation.message",
            ProductMethod::ConversationMessageStatus => "conversation.messageStatus",
            ProductMethod::ConversationAnswer => "conversation.answer",
            ProductMethod::ConversationPermissionReview => "conversation.permissionReview",
            ProductMethod::ConversationQuestionReview => "conversation.questionReview",
            ProductMethod::ConversationAnswerQuestion => "conversation.answerQuestion",
            ProductMethod::ConversationCancel => "conversation.cancel",
            ProductMethod::ConversationClose => "conversation.close",
            ProductMethod::ConversationArchive => "conversation.archive",
            ProductMethod::ConversationUnarchive => "conversation.unarchive",
            ProductMethod::ConversationRename => "conversation.rename",
            ProductMethod::ConversationDecisions => "conversation.decisions",
            ProductMethod::ConversationPauseAutoPick => "conversation.pauseAutoPick",
            ProductMethod::DecisionExplain => "decision.explain",
            ProductMethod::DecisionLog => "decision.log",
            ProductMethod::DecisionOverview => "decision.overview",
            ProductMethod::DecisionHelperSettings => "decision.helperSettings",
            ProductMethod::DecisionSetHelper => "decision.setHelper",
            ProductMethod::DecisionHelperQueue => "decision.helperQueue",
            ProductMethod::DecisionShowAnyway => "decision.showAnyway",
            ProductMethod::DecisionForgetNote => "decision.forgetNote",
            ProductMethod::ProjectRules => "project.rules",
            ProductMethod::RuleChange => "rule.change",
            ProductMethod::ConversationDelete => "conversation.delete",
            ProductMethod::ConversationReorder => "conversation.reorder",
            ProductMethod::ArtifactRead => "artifact.read",
            ProductMethod::ArtifactGet => "artifact.get",
            ProductMethod::ArtifactVersions => "artifact.versions",
            ProductMethod::ArtifactLibrary => "artifact.library",
            ProductMethod::ArtifactOpened => "artifact.opened",
            ProductMethod::ArtifactRevise => "artifact.revise",
            ProductMethod::ArtifactSave => "artifact.save",
            ProductMethod::TabOpen => "tab.open",
            ProductMethod::RecordList => "record.list",
            ProductMethod::RecordRead => "record.read",
            ProductMethod::RecordWrite => "record.write",
            ProductMethod::RecordDelete => "record.delete",
            ProductMethod::ReferenceOpen => "reference.open",
            ProductMethod::ArtifactComments => "artifact.comments",
            ProductMethod::ArtifactReplies => "artifact.replies",
            ProductMethod::ArtifactComment => "artifact.comment",
            ProductMethod::ArtifactReply => "artifact.reply",
            ProductMethod::ArtifactResolve => "artifact.resolve",
            ProductMethod::AttachmentBegin => "attachment.begin",
            ProductMethod::AttachmentWrite => "attachment.write",
            ProductMethod::AgentAccountList => "agentAccount.list",
            ProductMethod::AgentAccountAdd => "agentAccount.add",
            ProductMethod::AgentAccountRename => "agentAccount.rename",
            ProductMethod::AgentAccountSetDefault => "agentAccount.setDefault",
            ProductMethod::AgentAccountSetKey => "agentAccount.setKey",
            ProductMethod::AgentAccountRemove => "agentAccount.remove",
            ProductMethod::AgentAccountSignInCommand => "agentAccount.signInCommand",
            ProductMethod::AgentsList => "agents.list",
            ProductMethod::AgentsDescribe => "agents.describe",
            ProductMethod::AgentsApplyLaunchSources => "agents.applyLaunchSources",
            ProductMethod::AgentsSetLaunchSource => "agents.setLaunchSource",
            ProductMethod::AgentsSetNativeHooks => "agents.setNativeHooks",
            ProductMethod::AgentsFollow => "agents.follow",
            ProductMethod::FollowsStop => "follows.stop",
            ProductMethod::AgentsRuntimeStatus => "agents.runtimeStatus",
            ProductMethod::AgentsRecheckRuntimes => "agents.recheckRuntimes",
            ProductMethod::AgentsSetExecutablePath => "agents.setExecutablePath",
            ProductMethod::AgentsSetEnabled => "agents.setEnabled",
            ProductMethod::ConversationSetApprovalMode => "conversation.setApprovalMode",
            ProductMethod::ConversationSetUsageLimitAutoContinue => {
                "conversation.setUsageLimitAutoContinue"
            }
            ProductMethod::ConversationCatalogueHead => "conversation.catalogueHead",
            ProductMethod::ConversationCatalogueManifest => "conversation.catalogueManifest",
            ProductMethod::ConversationCatalogueResolve => "conversation.catalogueResolve",
            ProductMethod::McpCallTool => "mcp.callTool",
            ProductMethod::McpReadResource => "mcp.readResource",
            ProductMethod::McpReleaseApp => "mcp.releaseApp",
            ProductMethod::McpSendMessage => "mcp.sendMessage",
            ProductMethod::McpUpdateModelContext => "mcp.updateModelContext",
            ProductMethod::McpServersList => "mcpServers.list",
            ProductMethod::McpServersSave => "mcpServers.save",
            ProductMethod::McpServersRemove => "mcpServers.remove",
            ProductMethod::McpServersInspect => "mcpServers.inspect",
            ProductMethod::McpServersAuthorize => "mcpServers.authorize",
            ProductMethod::McpServersRevoke => "mcpServers.revoke",
            ProductMethod::AppsTrusted => "apps.trusted",
            ProductMethod::AppsUntrust => "apps.untrust",
            ProductMethod::AppsStarter => "apps.starter",
            ProductMethod::AppsReview => "apps.review",
            ProductMethod::AppsInstall => "apps.install",
            ProductMethod::AppsUpdate => "apps.update",
            ProductMethod::AppsInstalled => "apps.installed",
            ProductMethod::AppsRead => "apps.read",
            ProductMethod::AppsCatalogue => "apps.catalogue",
            ProductMethod::AppsCatalogueRead => "apps.catalogueRead",
            ProductMethod::AppsUninstall => "apps.uninstall",
            ProductMethod::AppsApproveVersion => "apps.approveVersion",
            ProductMethod::AppsBlockSource => "apps.blockSource",
            ProductMethod::AppsSetMounted => "apps.setMounted",
            ProductMethod::AppsPermissions => "apps.permissions",
            ProductMethod::AppsSetPermission => "apps.setPermission",
            ProductMethod::AppsIssueCredential => "apps.issueCredential",
            ProductMethod::AppsRevokeCredentials => "apps.revokeCredentials",
            ProductMethod::AppsStop => "apps.stop",
            ProductMethod::AppsTransferBegin => "apps.transferBegin",
            ProductMethod::AppsTransferWrite => "apps.transferWrite",
            ProductMethod::AppsTransferRead => "apps.transferRead",
            ProductMethod::PhoneEndpoint => "phone.endpoint",
            ProductMethod::PhoneAuthorize => "phone.authorize",
            ProductMethod::PhoneStatus => "phone.status",
            ProductMethod::PairingCreate => "pairing.create",
            ProductMethod::PairingPending => "pairing.pending",
            ProductMethod::PairingStatus => "pairing.status",
            ProductMethod::PairingApprove => "pairing.approve",
            ProductMethod::PairingDeny => "pairing.deny",
            ProductMethod::PairingCancel => "pairing.cancel",
            ProductMethod::PairingSetLinking => "pairing.setLinking",
            ProductMethod::PairingSetTunnel => "pairing.setTunnel",
            ProductMethod::PairingTunnel => "pairing.tunnel",
            ProductMethod::GithubLiveEvents => "github.liveEvents",
            ProductMethod::GithubStatus => "github.status",
            ProductMethod::GithubConnect => "github.connect",
            ProductMethod::DevicesList => "devices.list",
            ProductMethod::GithubCancel => "github.cancel",
            ProductMethod::GithubDisconnect => "github.disconnect",
            ProductMethod::GithubRepositories => "github.repositories",
            ProductMethod::GithubFeed => "github.feed",
            ProductMethod::GithubComments => "github.comments",
            ProductMethod::GithubAddComment => "github.addComment",
            ProductMethod::GithubReactComment => "github.reactComment",
            ProductMethod::GithubUnreactComment => "github.unreactComment",
            ProductMethod::PeerEnroll => "peer.enroll",
            ProductMethod::PeerList => "peer.list",
            ProductMethod::PeerForget => "peer.forget",
            ProductMethod::PeerRelay => "peer.relay",
            ProductMethod::PeerFollow => "peer.follow",
            ProductMethod::RemoteList => "remote.list",
            ProductMethod::RemoteAdd => "remote.add",
            ProductMethod::RemoteRemove => "remote.remove",
            ProductMethod::RemoteCredential => "remote.credential",
            ProductMethod::GrantsSubscribe => "grants.subscribe",
            ProductMethod::GrantsPage => "grants.page",
            ProductMethod::GrantsUnsubscribe => "grants.unsubscribe",
            ProductMethod::ConversationSubscribe => "conversation.subscribe",
            ProductMethod::ConversationSubscribeList => "conversation.subscribeList",
            ProductMethod::ConversationUnsubscribe => "conversation.unsubscribe",
            ProductMethod::ConversationShare => "conversation.share",
            ProductMethod::ConversationUnshare => "conversation.unshare",
            ProductMethod::ConversationShares => "conversation.shares",
            ProductMethod::DirectoryShare => "directory.share",
            ProductMethod::DirectoryRevoke => "directory.revoke",
            ProductMethod::DirectoryGrants => "directory.grants",
            ProductMethod::ConversationPermissionRules => "conversation.permissionRules",
            ProductMethod::ConversationRevokePermissionRule => "conversation.revokePermissionRule",
            ProductMethod::WorkspacePublish => "workspace.publish",
            ProductMethod::WorkspaceAnswer => "workspace.answer",
            ProductMethod::WorkspaceRead => "workspace.read",
            ProductMethod::WorkspaceArrange => "workspace.arrange",
            ProductMethod::WorkspaceClosePane => "workspace.closePane",
            ProductMethod::ChannelCreate => "channel.create",
            ProductMethod::OwnerTransfer => "owner.transfer",
            ProductMethod::OwnerChoices => "owner.choices",
            ProductMethod::OwnerPeople => "owner.people",
            ProductMethod::ChannelList => "channel.list",
            ProductMethod::ChannelSetCoordinator => "channel.setCoordinator",
            ProductMethod::ChannelSetDefaults => "channel.setDefaults",
            ProductMethod::ChannelSetHome => "channel.setHome",
            ProductMethod::ChannelFolderPack => "channel.folderPack",
            ProductMethod::ChannelFolderRead => "channel.folderRead",
            ProductMethod::ChannelIcon => "channel.icon",
            ProductMethod::ChannelFolderSeed => "channel.folderSeed",
            ProductMethod::ReplyStyleRead => "replyStyle.read",
            ProductMethod::ReplyStyleSet => "replyStyle.set",
            ProductMethod::ConversationSubscribeEvents => "conversation.subscribeEvents",
            ProductMethod::ConversationReadEarlier => "conversation.readEarlier",
            ProductMethod::ConversationWhoami => "conversation.whoami",
            ProductMethod::ConversationReadTranscript => "conversation.readTranscript",
            ProductMethod::ConversationSearchTranscript => "conversation.searchTranscript",
            ProductMethod::ConversationReadAttachment => "conversation.readAttachment",
            ProductMethod::ConversationPeek => "conversation.peek",
            ProductMethod::ConversationSetModel => "conversation.setModel",
            ProductMethod::ConversationSwitchAgent => "conversation.switchAgent",
            ProductMethod::ConversationStartFresh => "conversation.startFresh",
            ProductMethod::ConversationFork => "conversation.fork",
            ProductMethod::VaultStatus => "vault.status",
            ProductMethod::VaultSetup => "vault.setup",
            ProductMethod::VaultUnlock => "vault.unlock",
            ProductMethod::VaultChangePassphrase => "vault.changePassphrase",
            ProductMethod::VaultMakeRecoveryCode => "vault.makeRecoveryCode",
            ProductMethod::VaultConfirmRecoveryCode => "vault.confirmRecoveryCode",
            ProductMethod::VaultUnlockWithRecoveryCode => "vault.unlockWithRecoveryCode",
            ProductMethod::VaultLock => "vault.lock",
            ProductMethod::BoatStatus => "boat.status",
            ProductMethod::BoatSave => "boat.save",
            ProductMethod::BoatSignIn => "boat.signIn",
            ProductMethod::BoatCancelSignIn => "boat.cancelSignIn",
            ProductMethod::BoatDisconnect => "boat.disconnect",
            ProductMethod::Agent37Status => "agent37.status",
            ProductMethod::Agent37Save => "agent37.save",
            ProductMethod::Agent37Disconnect => "agent37.disconnect",
            ProductMethod::CloudRead => "cloud.read",
            ProductMethod::CloudChoose => "cloud.choose",
            ProductMethod::PreviewOpen => "preview.open",
            ProductMethod::CloudAwsProfiles => "cloud.aws.profiles",
            ProductMethod::CloudAwsBegin => "cloud.aws.begin",
            ProductMethod::CloudAwsRead => "cloud.aws.read",
            ProductMethod::CloudAwsPlan => "cloud.aws.plan",
            ProductMethod::CloudAwsBack => "cloud.aws.back",
            ProductMethod::CloudAwsApprove => "cloud.aws.approve",
            ProductMethod::CloudAwsRemove => "cloud.aws.remove",
            ProductMethod::CloudAwsAgain => "cloud.aws.again",
            ProductMethod::CloudAwsClose => "cloud.aws.close",
            ProductMethod::CloudAwsGateway => "cloud.aws.gateway",
            ProductMethod::CloudBoxesList => "cloud.boxes.list",
            ProductMethod::CloudBoxesCreate => "cloud.boxes.create",
            ProductMethod::CloudBoxesEnsure => "cloud.boxes.ensure",
            ProductMethod::CloudBoxesWake => "cloud.boxes.wake",
            ProductMethod::CloudBoxesSleep => "cloud.boxes.sleep",
            ProductMethod::CloudBoxesRename => "cloud.boxes.rename",
            ProductMethod::CloudBoxesDelete => "cloud.boxes.delete",
            ProductMethod::ConversationWebhookCursor => "conversation.webhook.cursor",
            ProductMethod::ConversationWebhookReset => "conversation.webhook.reset",
            ProductMethod::ConversationResetSandbox => "conversation.resetSandbox",
            ProductMethod::VoiceStatus => "voice.status",
            ProductMethod::VoiceSaveKey => "voice.saveKey",
            ProductMethod::VoiceForgetKey => "voice.forgetKey",
            ProductMethod::VoiceStartCall => "voice.startCall",
            ProductMethod::VoiceRead => "voice.read",
            ProductMethod::VoiceRenewCall => "voice.renewCall",
            ProductMethod::VoiceEndCall => "voice.endCall",
            ProductMethod::TerminalOpen => "terminal.open",
            ProductMethod::TerminalList => "terminal.list",
            ProductMethod::TerminalAttach => "terminal.attach",
            ProductMethod::TerminalFocus => "terminal.focus",
            ProductMethod::TerminalFit => "terminal.fit",
            ProductMethod::TerminalDetach => "terminal.detach",
            ProductMethod::TerminalInput => "terminal.input",
            ProductMethod::TerminalHistory => "terminal.history",
            ProductMethod::TerminalRead => "terminal.read",
            ProductMethod::TerminalClose => "terminal.close",
            ProductMethod::TerminalRename => "terminal.rename",
            ProductMethod::TerminalResumeSettings => "terminal.resumeSettings",
            ProductMethod::TerminalSetResumeSettings => "terminal.setResumeSettings",
            ProductMethod::TerminalForgetSaved => "terminal.forgetSaved",
            ProductMethod::IssueCreate => "issue.create",
            ProductMethod::IssueList => "issue.list",
            ProductMethod::IssueRead => "issue.read",
            ProductMethod::IssueSlot => "issue.slot",
            ProductMethod::IssueSlotCall => "issue.slotCall",
            ProductMethod::IssueSlotClose => "issue.slotClose",
            ProductMethod::IssueReadText => "issue.readText",
            ProductMethod::IssueUpdate => "issue.update",
            ProductMethod::IssueSetStatus => "issue.setStatus",
            ProductMethod::IssueHandOff => "issue.handOff",
            ProductMethod::IssueSetHelper => "issue.setHelper",
            ProductMethod::IssueComment => "issue.comment",
            ProductMethod::IssueLinkExternal => "issue.linkExternal",
            ProductMethod::ChangesRead => "changes.read",
            ProductMethod::ChangesFile => "changes.file",
            ProductMethod::ChangesGuideRead => "changes.guide.read",
            ProductMethod::ChangesGuideSet => "changes.guide.set",
            ProductMethod::IssueReadSource => "issue.readSource",
            ProductMethod::IssueSetSource => "issue.setSource",
            ProductMethod::IssueSync => "issue.sync",
            ProductMethod::IssueReadGithub => "issue.readGithub",
            ProductMethod::IssueFollow => "issue.follow",
            ProductMethod::IssueChildren => "issue.children",
            ProductMethod::ShareGrant => "share.grant",
            ProductMethod::ShareRevoke => "share.revoke",
            ProductMethod::ShareList => "share.list",
            ProductMethod::ShareReceived => "share.received",
            ProductMethod::ShareChats => "share.chats",
            ProductMethod::ShareCandidates => "share.candidates",
            ProductMethod::OrgKeys => "org.keys",
            ProductMethod::OrgAttestGateway => "org.attestGateway",
            ProductMethod::OrgAttestSession => "org.attestSession",
            ProductMethod::ShareOffer => "share.offer",
            ProductMethod::ShareOfferRevoke => "share.offerRevoke",
            ProductMethod::ShareOffers => "share.offers",
            ProductMethod::OrgLink => "org.link",
            ProductMethod::OrgGatewayProof => "org.gatewayProof",
            ProductMethod::OrgUnlink => "org.unlink",
            ProductMethod::EnterpriseStatus => "enterprise.status",
            ProductMethod::EnterpriseLeave => "enterprise.leave",
            ProductMethod::EnterpriseInspectInvite => "enterprise.inspectInvite",
            ProductMethod::EnterpriseJoin => "enterprise.join",
            ProductMethod::EnterpriseRepin => "enterprise.repin",
            ProductMethod::EnterpriseInvites => "enterprise.invites",
            ProductMethod::EnterprisePrepareAdmin => "enterprise.prepareAdmin",
            ProductMethod::EnterpriseInvite => "enterprise.invite",
            ProductMethod::EnterpriseWithdrawInvite => "enterprise.withdrawInvite",
            ProductMethod::EnterpriseRemoveOrg => "enterprise.removeOrg",
            ProductMethod::EnterpriseSetPolicy => "enterprise.setPolicy",
            ProductMethod::EnterpriseSetIdentity => "enterprise.setIdentity",
            ProductMethod::EnterpriseAdminsSet => "enterprise.admins.set",
            ProductMethod::EnterprisePersonRename => "enterprise.person.rename",
            ProductMethod::EnterprisePersonSuspend => "enterprise.person.suspend",
            ProductMethod::EnterprisePersonRemove => "enterprise.person.remove",
            ProductMethod::EnterprisePersonRestore => "enterprise.person.restore",
            ProductMethod::EnterprisePeople => "enterprise.people",
            ProductMethod::OrgPolicyGet => "org.policy.get",
            ProductMethod::OrgPolicySet => "org.policy.set",
            ProductMethod::DirectorySearch => "directory.search",
            ProductMethod::DirectoryTeams => "directory.teams",
            ProductMethod::OrgLinkStatus => "org.linkStatus",
            ProductMethod::GuestRefresh => "guest.refresh",
            ProductMethod::GuestKey => "guest.key",
            ProductMethod::GuestDial => "guest.dial",
            ProductMethod::GuestHangUp => "guest.hangUp",
            ProductMethod::VisitorStatement => "visitor.statement",
            ProductMethod::BudgetList => "budget.list",
            ProductMethod::BudgetSet => "budget.set",
            ProductMethod::BudgetRemove => "budget.remove",
            ProductMethod::ModelUsageList => "modelUsage.list",
            ProductMethod::UsageSummary => "usage.summary",
            ProductMethod::ModelAccountGet => "modelAccount.get",
            ProductMethod::ModelAccountSetKey => "modelAccount.setKey",
            ProductMethod::ModelAccountClearKey => "modelAccount.clearKey",
            ProductMethod::ProfileList => "profile.list",
            ProductMethod::ProfileSave => "profile.save",
            ProductMethod::ProfileRemove => "profile.remove",
            ProductMethod::ProfileAttachConnector => "profile.attachConnector",
            ProductMethod::ProfileDetachConnector => "profile.detachConnector",
            ProductMethod::ConnectorList => "connector.list",
            ProductMethod::ConnectorCreate => "connector.create",
            ProductMethod::ConnectorRemove => "connector.remove",
            ProductMethod::ConversationSetProfile => "conversation.setProfile",
            ProductMethod::ConnectorAuthorize => "connector.authorize",
            ProductMethod::ConnectorRevoke => "connector.revoke",
            ProductMethod::GithubAppRead => "githubApp.read",
            ProductMethod::GithubAppRegister => "githubApp.register",
            ProductMethod::NessaCloudStatus => "nessaCloud.status",
            ProductMethod::NessaCloudSignIn => "nessaCloud.signIn",
            ProductMethod::NessaCloudCancelSignIn => "nessaCloud.cancelSignIn",
            ProductMethod::NessaCloudDisconnect => "nessaCloud.disconnect",
            ProductMethod::NessaCloudHooksList => "nessaCloudHooks.list",
            ProductMethod::NessaCloudHooksCreate => "nessaCloudHooks.create",
            ProductMethod::NessaCloudHooksSetSigningSecret => "nessaCloudHooks.setSigningSecret",
            ProductMethod::NessaCloudHooksRevoke => "nessaCloudHooks.revoke",
            ProductMethod::NessaCloudHooksDeadLetters => "nessaCloudHooks.deadLetters",
            ProductMethod::NessaCloudHooksDismissDeadLetter => "nessaCloudHooks.dismissDeadLetter",
            ProductMethod::ArtifactCreate => "artifact.create",
            ProductMethod::ArtifactRename => "artifact.rename",
            ProductMethod::ArtifactMove => "artifact.move",
            ProductMethod::ArtifactDelete => "artifact.delete",
            ProductMethod::ArtifactChats => "artifact.chats",
            ProductMethod::ArtifactLink => "artifact.link",
            ProductMethod::ArtifactUnlink => "artifact.unlink",
            ProductMethod::ArtifactFollow => "artifact.follow",
            ProductMethod::FolderList => "folder.list",
            ProductMethod::FolderCreate => "folder.create",
            ProductMethod::FolderRename => "folder.rename",
            ProductMethod::FolderMove => "folder.move",
            ProductMethod::FolderDelete => "folder.delete",
            ProductMethod::DocJoin => "doc.join",
            ProductMethod::DocKeep => "doc.keep",
            ProductMethod::DocPersonKey => "doc.personKey",
            ProductMethod::DocPart => "doc.part",
            ProductMethod::DocChange => "doc.change",
            ProductMethod::DocPresence => "doc.presence",
            ProductMethod::DocDone => "doc.done",
            ProductMethod::DocLeave => "doc.leave",
            ProductMethod::PageList => "page.list",
            ProductMethod::PageFind => "page.find",
            ProductMethod::PageRead => "page.read",
            ProductMethod::PageReleases => "page.releases",
            ProductMethod::PageSaves => "page.saves",
            ProductMethod::PageVisits => "page.visits",
            ProductMethod::PagePublish => "page.publish",
            ProductMethod::PageRestore => "page.restore",
            ProductMethod::PageRestoreSave => "page.restoreSave",
            ProductMethod::PageSetAccess => "page.setAccess",
            ProductMethod::PageReplaceLink => "page.replaceLink",
            ProductMethod::PageSetOptions => "page.setOptions",
            ProductMethod::PageSetLive => "page.setLive",
            ProductMethod::PageSetServerUnlock => "page.setServerUnlock",
            ProductMethod::PageTakeDown => "page.takeDown",
            ProductMethod::PageDelete => "page.delete",
            ProductMethod::PageInvite => "page.invite",
            ProductMethod::PageSetRole => "page.setRole",
            ProductMethod::PageRemovePerson => "page.removePerson",
            ProductMethod::PagePublishDraft => "page.publishDraft",
            ProductMethod::PageCloseDraft => "page.closeDraft",
            ProductMethod::PagePeople => "page.people",
            ProductMethod::PageCopy => "page.copy",
            ProductMethod::PageCheckOut => "page.checkOut",
            ProductMethod::PageStanding => "page.standing",
            ProductMethod::CopiesStatus => "copies.status",
            ProductMethod::CopiesSet => "copies.set",
            ProductMethod::CopiesSetArtifact => "copies.setArtifact",
            ProductMethod::CopiesComputers => "copies.computers",
            ProductMethod::CopiesList => "copies.list",
            ProductMethod::CopiesFind => "copies.find",
            ProductMethod::CopiesRead => "copies.read",
            ProductMethod::AccountKeyStatus => "accountKey.status",
            ProductMethod::AccountKeyCreate => "accountKey.create",
            ProductMethod::AccountKeyRequestApproval => "accountKey.requestApproval",
            ProductMethod::AccountKeyConfirmRequest => "accountKey.confirmRequest",
            ProductMethod::AccountKeyCancelRequest => "accountKey.cancelRequest",
            ProductMethod::AccountKeyApprovals => "accountKey.approvals",
            ProductMethod::AccountKeyApprove => "accountKey.approve",
            ProductMethod::AccountKeyDeny => "accountKey.deny",
            ProductMethod::AccountKeyRecover => "accountKey.recover",
            ProductMethod::AccountKeyDevices => "accountKey.devices",
            ProductMethod::AccountKeyRemoveDevice => "accountKey.removeDevice",
            ProductMethod::AccountKeyReplaceCode => "accountKey.replaceCode",
            ProductMethod::AccountKeyAcceptReplaced => "accountKey.acceptReplaced",
            ProductMethod::AccountKeySetServerAccess => "accountKey.setServerAccess",
            ProductMethod::AccountKeyUnlocks => "accountKey.unlocks",
            ProductMethod::NessaCloudUsage => "nessaCloud.usage",
            ProductMethod::ComputeAccounts => "compute.accounts",
            ProductMethod::ComputeConnect => "compute.connect",
            ProductMethod::ComputeDisconnect => "compute.disconnect",
            ProductMethod::ComputePrices => "compute.prices",
            ProductMethod::ComputeOffers => "compute.offers",
            ProductMethod::ComputeGroups => "compute.groups",
            ProductMethod::ComputeGroup => "compute.group",
            ProductMethod::ComputeStart => "compute.start",
            ProductMethod::ComputeStop => "compute.stop",
            ProductMethod::ComputeAddresses => "compute.addresses",
            ProductMethod::ComputeRun => "compute.run",
            ProductMethod::ComputeStartJob => "compute.startJob",
            ProductMethod::ComputeReadJob => "compute.readJob",
            ProductMethod::ComputeStopJob => "compute.stopJob",
        }
    }

    /// The grant Cedar is asked for; `None` when another owner admits the
    /// method (see [`action_for_method`]).
    pub const fn grant(self) -> Option<&'static str> {
        match self {
            ProductMethod::SessionAuthenticate => None,
            ProductMethod::AuthSession => None,
            ProductMethod::SessionRefresh => None,
            ProductMethod::ServerHealth => Some("machines.read"),
            ProductMethod::ServerReach => Some("machines.read"),
            ProductMethod::ProvidersCloseIssue => Some("issues.change"),
            ProductMethod::ProvidersProbe => Some("credential.manage"),
            ProductMethod::ServerActivity => Some("credential.manage"),
            ProductMethod::ServerDrain => Some("credential.manage"),
            ProductMethod::ServerReopen => Some("credential.manage"),
            ProductMethod::CredentialIssue => Some("credential.manage"),
            ProductMethod::CredentialIssueWindow => Some("credential.manage"),
            ProductMethod::CredentialList => Some("credential.manage"),
            ProductMethod::CredentialRevoke => Some("credential.manage"),
            ProductMethod::GroupList => Some("group.manage"),
            ProductMethod::GroupMembers => Some("group.manage"),
            ProductMethod::GroupCreate => Some("group.manage"),
            ProductMethod::PersonRename => Some("person.manage"),
            ProductMethod::PersonMembership => Some("person.manage"),
            ProductMethod::PersonInvite => Some("person.manage"),
            ProductMethod::PersonInvites => Some("person.manage"),
            ProductMethod::PersonWithdrawInvite => Some("person.manage"),
            ProductMethod::PersonRemove => Some("person.manage"),
            ProductMethod::PersonRestore => Some("person.manage"),
            ProductMethod::PersonSetRole => Some("person.manage"),
            ProductMethod::GroupRename => Some("group.manage"),
            ProductMethod::GroupMove => Some("group.manage"),
            ProductMethod::GroupDelete => Some("group.manage"),
            ProductMethod::GroupAddMember => Some("group.manage"),
            ProductMethod::GroupRemoveMember => Some("group.manage"),
            ProductMethod::BrowserLoginCode => Some("credential.manage"),
            ProductMethod::ConversationCreate => Some("sessions.change"),
            ProductMethod::ConversationRead => Some("sessions.read"),
            ProductMethod::ConversationRecordsHead => Some("sessions.history"),
            ProductMethod::ConversationRecordsPage => Some("sessions.history"),
            ProductMethod::ConversationList => Some("sessions.read"),
            ProductMethod::ConversationObserve => Some("sessions.read"),
            ProductMethod::ConversationSend => Some("sessions.change"),
            ProductMethod::ConversationSteer => Some("sessions.change"),
            ProductMethod::ConversationRemove => Some("sessions.change"),
            ProductMethod::ConversationStop => Some("sessions.change"),
            ProductMethod::ConversationReceipt => Some("sessions.read"),
            ProductMethod::ConversationMessage => Some("sessions.change"),
            ProductMethod::ConversationMessageStatus => Some("sessions.read"),
            ProductMethod::ConversationAnswer => Some("sessions.change"),
            ProductMethod::ConversationPermissionReview => Some("sessions.read"),
            ProductMethod::ConversationQuestionReview => Some("sessions.read"),
            ProductMethod::ConversationAnswerQuestion => Some("sessions.change"),
            ProductMethod::ConversationCancel => Some("sessions.change"),
            ProductMethod::ConversationClose => Some("sessions.change"),
            ProductMethod::ConversationArchive => Some("sessions.change"),
            ProductMethod::ConversationUnarchive => Some("sessions.change"),
            ProductMethod::ConversationRename => Some("sessions.change"),
            ProductMethod::ConversationDecisions => Some("sessions.read"),
            ProductMethod::ConversationPauseAutoPick => Some("sessions.change"),
            ProductMethod::DecisionExplain => Some("sessions.change"),
            ProductMethod::DecisionLog => Some("sessions.read"),
            ProductMethod::DecisionOverview => Some("sessions.read"),
            ProductMethod::DecisionHelperSettings => Some("sessions.read"),
            ProductMethod::DecisionSetHelper => Some("sessions.change"),
            ProductMethod::DecisionHelperQueue => Some("sessions.read"),
            ProductMethod::DecisionShowAnyway => Some("sessions.change"),
            ProductMethod::DecisionForgetNote => Some("sessions.change"),
            ProductMethod::ProjectRules => Some("projects.read"),
            ProductMethod::RuleChange => Some("projects.change"),
            ProductMethod::ConversationDelete => Some("sessions.change"),
            ProductMethod::ConversationReorder => Some("sessions.change"),
            ProductMethod::ArtifactRead => Some("artifacts.read"),
            ProductMethod::ArtifactGet => Some("artifacts.read"),
            ProductMethod::ArtifactVersions => Some("artifacts.read"),
            ProductMethod::ArtifactLibrary => Some("artifacts.read"),
            ProductMethod::ArtifactOpened => Some("artifacts.read"),
            ProductMethod::ArtifactRevise => Some("artifacts.change"),
            ProductMethod::ArtifactSave => Some("artifacts.change"),
            ProductMethod::TabOpen => Some("window.change"),
            ProductMethod::RecordList => Some("records.read"),
            ProductMethod::RecordRead => Some("records.read"),
            ProductMethod::RecordWrite => Some("records.change"),
            ProductMethod::RecordDelete => Some("records.change"),
            ProductMethod::ReferenceOpen => Some("window.change"),
            ProductMethod::ArtifactComments => Some("artifacts.read"),
            ProductMethod::ArtifactReplies => Some("artifacts.read"),
            ProductMethod::ArtifactComment => Some("artifacts.change"),
            ProductMethod::ArtifactReply => Some("artifacts.change"),
            ProductMethod::ArtifactResolve => Some("artifacts.change"),
            ProductMethod::AttachmentBegin => Some("artifacts.change"),
            ProductMethod::AttachmentWrite => Some("artifacts.change"),
            ProductMethod::AgentAccountList => Some("agents.read"),
            ProductMethod::AgentAccountAdd => Some("agents.change"),
            ProductMethod::AgentAccountRename => Some("agents.change"),
            ProductMethod::AgentAccountSetDefault => Some("agents.change"),
            ProductMethod::AgentAccountSetKey => Some("agents.change"),
            ProductMethod::AgentAccountRemove => Some("agents.change"),
            ProductMethod::AgentAccountSignInCommand => Some("agents.change"),
            ProductMethod::AgentsList => Some("agents.read"),
            ProductMethod::AgentsDescribe => Some("agents.read"),
            ProductMethod::AgentsApplyLaunchSources => Some("credential.manage"),
            ProductMethod::AgentsSetLaunchSource => Some("credential.manage"),
            ProductMethod::AgentsSetNativeHooks => Some("credential.manage"),
            ProductMethod::AgentsFollow => Some("agents.read"),
            ProductMethod::FollowsStop => None,
            ProductMethod::AgentsRuntimeStatus => Some("agents.read"),
            ProductMethod::AgentsRecheckRuntimes => Some("runtime.manage"),
            ProductMethod::AgentsSetExecutablePath => Some("runtime.manage"),
            ProductMethod::AgentsSetEnabled => Some("runtime.manage"),
            ProductMethod::ConversationSetApprovalMode => Some("sessions.change"),
            ProductMethod::ConversationSetUsageLimitAutoContinue => Some("credential.manage"),
            ProductMethod::ConversationCatalogueHead => Some("sessions.history"),
            ProductMethod::ConversationCatalogueManifest => Some("sessions.history"),
            ProductMethod::ConversationCatalogueResolve => Some("sessions.history"),
            ProductMethod::McpCallTool => Some("plugins.change"),
            ProductMethod::McpReadResource => Some("plugins.change"),
            ProductMethod::McpReleaseApp => Some("plugins.change"),
            ProductMethod::McpSendMessage => Some("plugins.change"),
            ProductMethod::McpUpdateModelContext => Some("plugins.change"),
            ProductMethod::McpServersList => Some("credential.manage"),
            ProductMethod::McpServersSave => Some("credential.manage"),
            ProductMethod::McpServersRemove => Some("credential.manage"),
            ProductMethod::McpServersInspect => Some("credential.manage"),
            ProductMethod::McpServersAuthorize => Some("credential.manage"),
            ProductMethod::McpServersRevoke => Some("credential.manage"),
            ProductMethod::AppsTrusted => Some("credential.manage"),
            ProductMethod::AppsUntrust => Some("credential.manage"),
            ProductMethod::AppsStarter => Some("credential.manage"),
            ProductMethod::AppsReview => Some("credential.manage"),
            ProductMethod::AppsInstall => Some("credential.manage"),
            ProductMethod::AppsUpdate => Some("credential.manage"),
            ProductMethod::AppsInstalled => Some("credential.manage"),
            ProductMethod::AppsRead => Some("credential.manage"),
            ProductMethod::AppsCatalogue => Some("credential.manage"),
            ProductMethod::AppsCatalogueRead => Some("credential.manage"),
            ProductMethod::AppsUninstall => Some("credential.manage"),
            ProductMethod::AppsApproveVersion => Some("org.policy.set"),
            ProductMethod::AppsBlockSource => Some("org.policy.set"),
            ProductMethod::AppsSetMounted => Some("credential.manage"),
            ProductMethod::AppsPermissions => Some("credential.manage"),
            ProductMethod::AppsSetPermission => Some("credential.manage"),
            ProductMethod::AppsIssueCredential => Some("credential.manage"),
            ProductMethod::AppsRevokeCredentials => Some("credential.manage"),
            ProductMethod::AppsStop => Some("credential.manage"),
            ProductMethod::AppsTransferBegin => Some("credential.manage"),
            ProductMethod::AppsTransferWrite => Some("credential.manage"),
            ProductMethod::AppsTransferRead => Some("plugins.read"),
            ProductMethod::PhoneEndpoint => Some("machines.read"),
            ProductMethod::PhoneAuthorize => Some("credential.manage"),
            ProductMethod::PhoneStatus => Some("credential.manage"),
            ProductMethod::PairingCreate => Some("credential.manage"),
            ProductMethod::PairingPending => Some("credential.manage"),
            ProductMethod::PairingStatus => Some("credential.manage"),
            ProductMethod::PairingApprove => Some("credential.manage"),
            ProductMethod::PairingDeny => Some("credential.manage"),
            ProductMethod::PairingCancel => Some("credential.manage"),
            ProductMethod::PairingSetLinking => Some("credential.manage"),
            ProductMethod::PairingSetTunnel => Some("credential.manage"),
            ProductMethod::PairingTunnel => Some("credential.manage"),
            ProductMethod::GithubLiveEvents => Some("credential.manage"),
            ProductMethod::GithubStatus => Some("credential.manage"),
            ProductMethod::GithubConnect => Some("credential.manage"),
            ProductMethod::DevicesList => Some("machines.read"),
            ProductMethod::GithubCancel => Some("credential.manage"),
            ProductMethod::GithubDisconnect => Some("credential.manage"),
            ProductMethod::GithubRepositories => Some("credential.manage"),
            ProductMethod::GithubFeed => Some("credential.manage"),
            ProductMethod::GithubComments => Some("credential.manage"),
            ProductMethod::GithubAddComment => Some("credential.manage"),
            ProductMethod::GithubReactComment => Some("credential.manage"),
            ProductMethod::GithubUnreactComment => Some("credential.manage"),
            ProductMethod::PeerEnroll => Some("credential.manage"),
            ProductMethod::PeerList => Some("credential.manage"),
            ProductMethod::PeerForget => Some("credential.manage"),
            ProductMethod::PeerRelay => Some("credential.manage"),
            ProductMethod::PeerFollow => Some("credential.manage"),
            ProductMethod::RemoteList => Some("machines.read"),
            ProductMethod::RemoteAdd => Some("credential.manage"),
            ProductMethod::RemoteRemove => Some("credential.manage"),
            ProductMethod::RemoteCredential => Some("credential.manage"),
            ProductMethod::GrantsSubscribe => Some("sharing.read"),
            ProductMethod::GrantsPage => Some("sharing.read"),
            ProductMethod::GrantsUnsubscribe => Some("sharing.read"),
            ProductMethod::ConversationSubscribe => Some("sessions.read"),
            ProductMethod::ConversationSubscribeList => Some("sessions.read"),
            ProductMethod::ConversationUnsubscribe => Some("sessions.read"),
            ProductMethod::ConversationShare => Some("credential.manage"),
            ProductMethod::ConversationUnshare => Some("credential.manage"),
            ProductMethod::ConversationShares => Some("credential.manage"),
            ProductMethod::DirectoryShare => Some("credential.manage"),
            ProductMethod::DirectoryRevoke => Some("credential.manage"),
            ProductMethod::DirectoryGrants => Some("credential.manage"),
            ProductMethod::ConversationPermissionRules => Some("sessions.read"),
            ProductMethod::ConversationRevokePermissionRule => Some("sessions.change"),
            ProductMethod::WorkspacePublish => Some("window.change"),
            ProductMethod::WorkspaceAnswer => Some("window.change"),
            ProductMethod::WorkspaceRead => Some("window.read"),
            ProductMethod::WorkspaceArrange => Some("window.change"),
            ProductMethod::WorkspaceClosePane => Some("window.change"),
            ProductMethod::ChannelCreate => Some("projects.change"),
            ProductMethod::OwnerTransfer => Some("organization.change"),
            ProductMethod::OwnerChoices => Some("organization.read"),
            ProductMethod::OwnerPeople => Some("organization.read"),
            ProductMethod::ChannelList => Some("projects.read"),
            ProductMethod::ChannelSetCoordinator => Some("projects.change"),
            ProductMethod::ChannelSetDefaults => Some("projects.change"),
            ProductMethod::ChannelSetHome => Some("projects.change"),
            ProductMethod::ChannelFolderPack => Some("projects.change"),
            ProductMethod::ChannelFolderRead => Some("projects.read"),
            ProductMethod::ChannelIcon => Some("projects.read"),
            ProductMethod::ChannelFolderSeed => Some("projects.change"),
            ProductMethod::ReplyStyleRead => Some("projects.read"),
            ProductMethod::ReplyStyleSet => Some("projects.change"),
            ProductMethod::ConversationSubscribeEvents => Some("sessions.read"),
            ProductMethod::ConversationReadEarlier => Some("sessions.read"),
            ProductMethod::ConversationWhoami => Some("sessions.history"),
            ProductMethod::ConversationReadTranscript => Some("sessions.history"),
            ProductMethod::ConversationSearchTranscript => Some("sessions.history"),
            ProductMethod::ConversationReadAttachment => Some("sessions.history"),
            ProductMethod::ConversationPeek => Some("sessions.read"),
            ProductMethod::ConversationSetModel => Some("sessions.change"),
            ProductMethod::ConversationSwitchAgent => Some("sessions.change"),
            ProductMethod::ConversationStartFresh => Some("sessions.change"),
            ProductMethod::ConversationFork => Some("sessions.change"),
            ProductMethod::VaultStatus => Some("credential.manage"),
            ProductMethod::VaultSetup => Some("credential.manage"),
            ProductMethod::VaultUnlock => Some("credential.manage"),
            ProductMethod::VaultChangePassphrase => Some("credential.manage"),
            ProductMethod::VaultMakeRecoveryCode => Some("credential.manage"),
            ProductMethod::VaultConfirmRecoveryCode => Some("credential.manage"),
            ProductMethod::VaultUnlockWithRecoveryCode => Some("credential.manage"),
            ProductMethod::VaultLock => Some("credential.manage"),
            ProductMethod::BoatStatus => Some("credential.manage"),
            ProductMethod::BoatSave => Some("credential.manage"),
            ProductMethod::BoatSignIn => Some("credential.manage"),
            ProductMethod::BoatCancelSignIn => Some("credential.manage"),
            ProductMethod::BoatDisconnect => Some("credential.manage"),
            ProductMethod::Agent37Status => Some("credential.manage"),
            ProductMethod::Agent37Save => Some("credential.manage"),
            ProductMethod::Agent37Disconnect => Some("credential.manage"),
            ProductMethod::CloudRead => Some("credential.manage"),
            ProductMethod::CloudChoose => Some("credential.manage"),
            ProductMethod::PreviewOpen => Some("credential.manage"),
            ProductMethod::CloudAwsProfiles => Some("credential.manage"),
            ProductMethod::CloudAwsBegin => Some("credential.manage"),
            ProductMethod::CloudAwsRead => Some("credential.manage"),
            ProductMethod::CloudAwsPlan => Some("credential.manage"),
            ProductMethod::CloudAwsBack => Some("credential.manage"),
            ProductMethod::CloudAwsApprove => Some("credential.manage"),
            ProductMethod::CloudAwsRemove => Some("credential.manage"),
            ProductMethod::CloudAwsAgain => Some("credential.manage"),
            ProductMethod::CloudAwsClose => Some("credential.manage"),
            ProductMethod::CloudAwsGateway => Some("credential.manage"),
            ProductMethod::CloudBoxesList => Some("credential.manage"),
            ProductMethod::CloudBoxesCreate => Some("credential.manage"),
            ProductMethod::CloudBoxesEnsure => Some("credential.manage"),
            ProductMethod::CloudBoxesWake => Some("credential.manage"),
            ProductMethod::CloudBoxesSleep => Some("credential.manage"),
            ProductMethod::CloudBoxesRename => Some("credential.manage"),
            ProductMethod::CloudBoxesDelete => Some("credential.manage"),
            ProductMethod::ConversationWebhookCursor => Some("credential.manage"),
            ProductMethod::ConversationWebhookReset => Some("credential.manage"),
            ProductMethod::ConversationResetSandbox => Some("sessions.change"),
            ProductMethod::VoiceStatus => Some("credential.manage"),
            ProductMethod::VoiceSaveKey => Some("credential.manage"),
            ProductMethod::VoiceForgetKey => Some("credential.manage"),
            ProductMethod::VoiceStartCall => Some("voice.change"),
            ProductMethod::VoiceRead => Some("voice.read"),
            ProductMethod::VoiceRenewCall => Some("voice.change"),
            ProductMethod::VoiceEndCall => Some("voice.change"),
            ProductMethod::TerminalOpen => Some("credential.manage"),
            ProductMethod::TerminalList => Some("credential.manage"),
            ProductMethod::TerminalAttach => Some("credential.manage"),
            ProductMethod::TerminalFocus => Some("credential.manage"),
            ProductMethod::TerminalFit => Some("credential.manage"),
            ProductMethod::TerminalDetach => Some("credential.manage"),
            ProductMethod::TerminalInput => Some("credential.manage"),
            ProductMethod::TerminalHistory => Some("credential.manage"),
            ProductMethod::TerminalRead => Some("credential.manage"),
            ProductMethod::TerminalClose => Some("credential.manage"),
            ProductMethod::TerminalRename => Some("credential.manage"),
            ProductMethod::TerminalResumeSettings => Some("credential.manage"),
            ProductMethod::TerminalSetResumeSettings => Some("credential.manage"),
            ProductMethod::TerminalForgetSaved => Some("credential.manage"),
            ProductMethod::IssueCreate => Some("issues.change"),
            ProductMethod::IssueList => Some("issues.read"),
            ProductMethod::IssueRead => Some("issues.read"),
            ProductMethod::IssueSlot => Some("issues.change"),
            ProductMethod::IssueSlotCall => Some("issues.change"),
            ProductMethod::IssueSlotClose => Some("issues.change"),
            ProductMethod::IssueReadText => Some("issues.read"),
            ProductMethod::IssueUpdate => Some("issues.change"),
            ProductMethod::IssueSetStatus => Some("issues.change"),
            ProductMethod::IssueHandOff => Some("issues.change"),
            ProductMethod::IssueSetHelper => Some("issues.change"),
            ProductMethod::IssueComment => Some("issues.change"),
            ProductMethod::IssueLinkExternal => Some("issues.change"),
            ProductMethod::ChangesRead => Some("projects.read"),
            ProductMethod::ChangesFile => Some("projects.read"),
            ProductMethod::ChangesGuideRead => Some("projects.read"),
            ProductMethod::ChangesGuideSet => Some("projects.change"),
            ProductMethod::IssueReadSource => Some("issues.read"),
            ProductMethod::IssueSetSource => Some("issues.change"),
            ProductMethod::IssueSync => Some("issues.change"),
            ProductMethod::IssueReadGithub => Some("issues.read"),
            ProductMethod::IssueFollow => Some("issues.read"),
            ProductMethod::IssueChildren => Some("issues.read"),
            ProductMethod::ShareGrant => Some("sharing.change"),
            ProductMethod::ShareRevoke => Some("sharing.change"),
            ProductMethod::ShareList => Some("sharing.read"),
            ProductMethod::ShareReceived => Some("sharing.read"),
            ProductMethod::ShareChats => Some("sharing.read"),
            ProductMethod::ShareCandidates => Some("sharing.read"),
            ProductMethod::OrgKeys => Some("organization.read"),
            ProductMethod::OrgAttestGateway => Some("organization.change"),
            ProductMethod::OrgAttestSession => Some("organization.change"),
            ProductMethod::ShareOffer => Some("sharing.change"),
            ProductMethod::ShareOfferRevoke => Some("sharing.change"),
            ProductMethod::ShareOffers => Some("sharing.read"),
            ProductMethod::OrgLink => Some("credential.manage"),
            ProductMethod::OrgGatewayProof => Some("credential.manage"),
            ProductMethod::OrgUnlink => Some("credential.manage"),
            ProductMethod::EnterpriseStatus => Some("organization.read"),
            ProductMethod::EnterpriseLeave => Some("credential.manage"),
            ProductMethod::EnterpriseInspectInvite => Some("credential.manage"),
            ProductMethod::EnterpriseJoin => Some("credential.manage"),
            ProductMethod::EnterpriseRepin => Some("credential.manage"),
            ProductMethod::EnterpriseInvites => Some("organization.read"),
            ProductMethod::EnterprisePrepareAdmin => Some("organization.read"),
            ProductMethod::EnterpriseInvite => Some("organization.change"),
            ProductMethod::EnterpriseWithdrawInvite => Some("organization.change"),
            ProductMethod::EnterpriseRemoveOrg => Some("organization.change"),
            ProductMethod::EnterpriseSetPolicy => Some("organization.change"),
            ProductMethod::EnterpriseSetIdentity => Some("organization.change"),
            ProductMethod::EnterpriseAdminsSet => Some("organization.change"),
            ProductMethod::EnterprisePersonRename => Some("organization.change"),
            ProductMethod::EnterprisePersonSuspend => Some("organization.change"),
            ProductMethod::EnterprisePersonRemove => Some("organization.change"),
            ProductMethod::EnterprisePersonRestore => Some("organization.change"),
            ProductMethod::EnterprisePeople => Some("organization.read"),
            ProductMethod::OrgPolicyGet => Some("organization.read"),
            ProductMethod::OrgPolicySet => Some("org.policy.set"),
            ProductMethod::DirectorySearch => Some("organization.read"),
            ProductMethod::DirectoryTeams => Some("organization.read"),
            ProductMethod::OrgLinkStatus => Some("organization.read"),
            ProductMethod::GuestRefresh => Some("sharing.change"),
            ProductMethod::GuestKey => Some("credential.manage"),
            ProductMethod::GuestDial => Some("credential.manage"),
            ProductMethod::GuestHangUp => Some("credential.manage"),
            ProductMethod::VisitorStatement => Some("organization.visit"),
            ProductMethod::BudgetList => Some("budget.manage"),
            ProductMethod::BudgetSet => Some("budget.manage"),
            ProductMethod::BudgetRemove => Some("budget.manage"),
            ProductMethod::ModelUsageList => Some("usage.read"),
            ProductMethod::UsageSummary => Some("usage.read"),
            ProductMethod::ModelAccountGet => Some("credential.manage"),
            ProductMethod::ModelAccountSetKey => Some("credential.manage"),
            ProductMethod::ModelAccountClearKey => Some("credential.manage"),
            ProductMethod::ProfileList => Some("organization.read"),
            ProductMethod::ProfileSave => Some("organization.change"),
            ProductMethod::ProfileRemove => Some("organization.change"),
            ProductMethod::ProfileAttachConnector => Some("organization.change"),
            ProductMethod::ProfileDetachConnector => Some("organization.change"),
            ProductMethod::ConnectorList => Some("organization.read"),
            ProductMethod::ConnectorCreate => Some("organization.change"),
            ProductMethod::ConnectorRemove => Some("organization.change"),
            ProductMethod::ConversationSetProfile => Some("sessions.change"),
            ProductMethod::ConnectorAuthorize => Some("organization.change"),
            ProductMethod::ConnectorRevoke => Some("organization.change"),
            ProductMethod::GithubAppRead => Some("organization.read"),
            ProductMethod::GithubAppRegister => Some("organization.change"),
            ProductMethod::NessaCloudStatus => Some("credential.manage"),
            ProductMethod::NessaCloudSignIn => Some("credential.manage"),
            ProductMethod::NessaCloudCancelSignIn => Some("credential.manage"),
            ProductMethod::NessaCloudDisconnect => Some("credential.manage"),
            ProductMethod::NessaCloudHooksList => Some("credential.manage"),
            ProductMethod::NessaCloudHooksCreate => Some("credential.manage"),
            ProductMethod::NessaCloudHooksSetSigningSecret => Some("credential.manage"),
            ProductMethod::NessaCloudHooksRevoke => Some("credential.manage"),
            ProductMethod::NessaCloudHooksDeadLetters => Some("credential.manage"),
            ProductMethod::NessaCloudHooksDismissDeadLetter => Some("credential.manage"),
            ProductMethod::ArtifactCreate => Some("artifacts.change"),
            ProductMethod::ArtifactRename => Some("artifacts.change"),
            ProductMethod::ArtifactMove => Some("artifacts.change"),
            ProductMethod::ArtifactDelete => Some("artifacts.change"),
            ProductMethod::ArtifactChats => Some("artifacts.read"),
            ProductMethod::ArtifactLink => Some("artifacts.change"),
            ProductMethod::ArtifactUnlink => Some("artifacts.change"),
            ProductMethod::ArtifactFollow => Some("artifacts.read"),
            ProductMethod::FolderList => Some("artifacts.read"),
            ProductMethod::FolderCreate => Some("artifacts.change"),
            ProductMethod::FolderRename => Some("artifacts.change"),
            ProductMethod::FolderMove => Some("artifacts.change"),
            ProductMethod::FolderDelete => Some("artifacts.change"),
            ProductMethod::DocJoin => Some("docs.read"),
            ProductMethod::DocKeep => Some("docs.read"),
            ProductMethod::DocPersonKey => Some("docs.read"),
            ProductMethod::DocPart => Some("docs.read"),
            ProductMethod::DocChange => Some("docs.change"),
            ProductMethod::DocPresence => Some("docs.read"),
            ProductMethod::DocDone => Some("docs.change"),
            ProductMethod::DocLeave => Some("docs.read"),
            ProductMethod::PageList => Some("page.read"),
            ProductMethod::PageFind => Some("page.read"),
            ProductMethod::PageRead => Some("page.read"),
            ProductMethod::PageReleases => Some("page.read"),
            ProductMethod::PageSaves => Some("page.read"),
            ProductMethod::PageVisits => Some("page.read"),
            ProductMethod::PagePublish => Some("page.publish"),
            ProductMethod::PageRestore => Some("page.publish"),
            ProductMethod::PageRestoreSave => Some("page.publish"),
            ProductMethod::PageSetAccess => Some("page.share"),
            ProductMethod::PageReplaceLink => Some("page.share"),
            ProductMethod::PageSetOptions => Some("page.share"),
            ProductMethod::PageSetLive => Some("page.share"),
            ProductMethod::PageSetServerUnlock => Some("page.share"),
            ProductMethod::PageTakeDown => Some("page.publish"),
            ProductMethod::PageDelete => Some("page.publish"),
            ProductMethod::PageInvite => Some("page.share"),
            ProductMethod::PageSetRole => Some("page.share"),
            ProductMethod::PageRemovePerson => Some("page.share"),
            ProductMethod::PagePublishDraft => Some("page.publish"),
            ProductMethod::PageCloseDraft => Some("page.publish"),
            ProductMethod::PagePeople => Some("page.read"),
            ProductMethod::PageCopy => Some("page.publish"),
            ProductMethod::PageCheckOut => Some("page.publish"),
            ProductMethod::PageStanding => Some("page.read"),
            ProductMethod::CopiesStatus => Some("copies.read"),
            ProductMethod::CopiesSet => Some("copies.manage"),
            ProductMethod::CopiesSetArtifact => Some("copies.manage"),
            ProductMethod::CopiesComputers => Some("copies.read"),
            ProductMethod::CopiesList => Some("copies.read"),
            ProductMethod::CopiesFind => Some("copies.read"),
            ProductMethod::CopiesRead => Some("copies.read"),
            ProductMethod::AccountKeyStatus => Some("accountKey.read"),
            ProductMethod::AccountKeyCreate => Some("accountKey.manage"),
            ProductMethod::AccountKeyRequestApproval => Some("accountKey.manage"),
            ProductMethod::AccountKeyConfirmRequest => Some("accountKey.manage"),
            ProductMethod::AccountKeyCancelRequest => Some("accountKey.manage"),
            ProductMethod::AccountKeyApprovals => Some("accountKey.read"),
            ProductMethod::AccountKeyApprove => Some("accountKey.manage"),
            ProductMethod::AccountKeyDeny => Some("accountKey.manage"),
            ProductMethod::AccountKeyRecover => Some("accountKey.manage"),
            ProductMethod::AccountKeyDevices => Some("accountKey.read"),
            ProductMethod::AccountKeyRemoveDevice => Some("accountKey.manage"),
            ProductMethod::AccountKeyReplaceCode => Some("accountKey.manage"),
            ProductMethod::AccountKeyAcceptReplaced => Some("accountKey.manage"),
            ProductMethod::AccountKeySetServerAccess => Some("accountKey.manage"),
            ProductMethod::AccountKeyUnlocks => Some("accountKey.read"),
            ProductMethod::NessaCloudUsage => Some("credential.manage"),
            ProductMethod::ComputeAccounts => Some("credential.manage"),
            ProductMethod::ComputeConnect => Some("credential.manage"),
            ProductMethod::ComputeDisconnect => Some("credential.manage"),
            ProductMethod::ComputePrices => Some("credential.manage"),
            ProductMethod::ComputeOffers => Some("credential.manage"),
            ProductMethod::ComputeGroups => Some("credential.manage"),
            ProductMethod::ComputeGroup => Some("credential.manage"),
            ProductMethod::ComputeStart => Some("credential.manage"),
            ProductMethod::ComputeStop => Some("credential.manage"),
            ProductMethod::ComputeAddresses => Some("credential.manage"),
            ProductMethod::ComputeRun => Some("credential.manage"),
            ProductMethod::ComputeStartJob => Some("credential.manage"),
            ProductMethod::ComputeReadJob => Some("credential.manage"),
            ProductMethod::ComputeStopJob => Some("credential.manage"),
        }
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        match self {
            ProductMethod::SessionAuthenticate => None,
            ProductMethod::AuthSession => None,
            ProductMethod::SessionRefresh => None,
            ProductMethod::ServerHealth => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ServerReach => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ProvidersCloseIssue => None,
            ProductMethod::ProvidersProbe => None,
            ProductMethod::ServerActivity => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ServerDrain => None,
            ProductMethod::ServerReopen => None,
            ProductMethod::CredentialIssue => None,
            ProductMethod::CredentialIssueWindow => None,
            ProductMethod::CredentialList => None,
            ProductMethod::CredentialRevoke => None,
            ProductMethod::GroupList => None,
            ProductMethod::GroupMembers => None,
            ProductMethod::GroupCreate => None,
            ProductMethod::PersonRename => None,
            ProductMethod::PersonMembership => None,
            ProductMethod::PersonInvite => None,
            ProductMethod::PersonInvites => None,
            ProductMethod::PersonWithdrawInvite => None,
            ProductMethod::PersonRemove => None,
            ProductMethod::PersonRestore => None,
            ProductMethod::PersonSetRole => None,
            ProductMethod::GroupRename => None,
            ProductMethod::GroupMove => None,
            ProductMethod::GroupDelete => None,
            ProductMethod::GroupAddMember => None,
            ProductMethod::GroupRemoveMember => None,
            ProductMethod::BrowserLoginCode => None,
            ProductMethod::ConversationCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRecordsHead => None,
            ProductMethod::ConversationRecordsPage => None,
            ProductMethod::ConversationList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationObserve => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationSend => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationSteer => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRemove => None,
            ProductMethod::ConversationStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationReceipt => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationMessage => None,
            ProductMethod::ConversationMessageStatus => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Chats,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ConversationAnswer => None,
            ProductMethod::ConversationPermissionReview => None,
            ProductMethod::ConversationQuestionReview => None,
            ProductMethod::ConversationAnswerQuestion => None,
            ProductMethod::ConversationCancel => None,
            ProductMethod::ConversationClose => None,
            ProductMethod::ConversationArchive => None,
            ProductMethod::ConversationUnarchive => None,
            ProductMethod::ConversationRename => None,
            ProductMethod::ConversationDecisions => None,
            ProductMethod::ConversationPauseAutoPick => None,
            ProductMethod::DecisionExplain => None,
            ProductMethod::DecisionLog => None,
            ProductMethod::DecisionOverview => None,
            ProductMethod::DecisionHelperSettings => None,
            ProductMethod::DecisionSetHelper => None,
            ProductMethod::DecisionHelperQueue => None,
            ProductMethod::DecisionShowAnyway => None,
            ProductMethod::DecisionForgetNote => None,
            ProductMethod::ProjectRules => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RuleChange => None,
            ProductMethod::ConversationDelete => None,
            ProductMethod::ConversationReorder => None,
            ProductMethod::ArtifactRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactVersions => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactLibrary => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactOpened => None,
            ProductMethod::ArtifactRevise => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactSave => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::TabOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordWrite => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ReferenceOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactComments => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactReplies => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactComment => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactReply => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactResolve => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AttachmentBegin => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AttachmentWrite => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentAccountList => None,
            ProductMethod::AgentAccountAdd => None,
            ProductMethod::AgentAccountRename => None,
            ProductMethod::AgentAccountSetDefault => None,
            ProductMethod::AgentAccountSetKey => None,
            ProductMethod::AgentAccountRemove => None,
            ProductMethod::AgentAccountSignInCommand => None,
            ProductMethod::AgentsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsDescribe => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsApplyLaunchSources => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Agents,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::AgentsSetLaunchSource => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsSetNativeHooks => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsFollow => None,
            ProductMethod::FollowsStop => None,
            ProductMethod::AgentsRuntimeStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsRecheckRuntimes => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsSetExecutablePath => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Agents,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::AgentsSetEnabled => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ConversationSetApprovalMode => None,
            ProductMethod::ConversationSetUsageLimitAutoContinue => None,
            ProductMethod::ConversationCatalogueHead => None,
            ProductMethod::ConversationCatalogueManifest => None,
            ProductMethod::ConversationCatalogueResolve => None,
            ProductMethod::McpCallTool => None,
            ProductMethod::McpReadResource => None,
            ProductMethod::McpReleaseApp => None,
            ProductMethod::McpSendMessage => None,
            ProductMethod::McpUpdateModelContext => None,
            ProductMethod::McpServersList => None,
            ProductMethod::McpServersSave => None,
            ProductMethod::McpServersRemove => None,
            ProductMethod::McpServersInspect => None,
            ProductMethod::McpServersAuthorize => None,
            ProductMethod::McpServersRevoke => None,
            ProductMethod::AppsTrusted => None,
            ProductMethod::AppsUntrust => None,
            ProductMethod::AppsStarter => None,
            ProductMethod::AppsReview => None,
            ProductMethod::AppsInstall => None,
            ProductMethod::AppsUpdate => None,
            ProductMethod::AppsInstalled => None,
            ProductMethod::AppsRead => None,
            ProductMethod::AppsCatalogue => None,
            ProductMethod::AppsCatalogueRead => None,
            ProductMethod::AppsUninstall => None,
            ProductMethod::AppsApproveVersion => None,
            ProductMethod::AppsBlockSource => None,
            ProductMethod::AppsSetMounted => None,
            ProductMethod::AppsPermissions => None,
            ProductMethod::AppsSetPermission => None,
            ProductMethod::AppsIssueCredential => None,
            ProductMethod::AppsRevokeCredentials => None,
            ProductMethod::AppsStop => None,
            ProductMethod::AppsTransferBegin => None,
            ProductMethod::AppsTransferWrite => None,
            ProductMethod::AppsTransferRead => None,
            ProductMethod::PhoneEndpoint => None,
            ProductMethod::PhoneAuthorize => None,
            ProductMethod::PhoneStatus => None,
            ProductMethod::PairingCreate => None,
            ProductMethod::PairingPending => None,
            ProductMethod::PairingStatus => None,
            ProductMethod::PairingApprove => None,
            ProductMethod::PairingDeny => None,
            ProductMethod::PairingCancel => None,
            ProductMethod::PairingSetLinking => None,
            ProductMethod::PairingSetTunnel => None,
            ProductMethod::PairingTunnel => None,
            ProductMethod::GithubLiveEvents => None,
            ProductMethod::GithubStatus => None,
            ProductMethod::GithubConnect => None,
            ProductMethod::DevicesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::GithubCancel => None,
            ProductMethod::GithubDisconnect => None,
            ProductMethod::GithubRepositories => None,
            ProductMethod::GithubFeed => None,
            ProductMethod::GithubComments => None,
            ProductMethod::GithubAddComment => None,
            ProductMethod::GithubReactComment => None,
            ProductMethod::GithubUnreactComment => None,
            ProductMethod::PeerEnroll => None,
            ProductMethod::PeerList => None,
            ProductMethod::PeerForget => None,
            ProductMethod::PeerRelay => None,
            ProductMethod::PeerFollow => None,
            ProductMethod::RemoteList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteAdd => None,
            ProductMethod::RemoteRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteCredential => None,
            ProductMethod::GrantsSubscribe => None,
            ProductMethod::GrantsPage => None,
            ProductMethod::GrantsUnsubscribe => None,
            ProductMethod::ConversationSubscribe => None,
            ProductMethod::ConversationSubscribeList => None,
            ProductMethod::ConversationUnsubscribe => None,
            ProductMethod::ConversationShare => None,
            ProductMethod::ConversationUnshare => None,
            ProductMethod::ConversationShares => None,
            ProductMethod::DirectoryShare => None,
            ProductMethod::DirectoryRevoke => None,
            ProductMethod::DirectoryGrants => None,
            ProductMethod::ConversationPermissionRules => None,
            ProductMethod::ConversationRevokePermissionRule => None,
            ProductMethod::WorkspacePublish => None,
            ProductMethod::WorkspaceAnswer => None,
            ProductMethod::WorkspaceRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkspaceArrange => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkspaceClosePane => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ChannelCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::OwnerTransfer => None,
            ProductMethod::OwnerChoices => None,
            ProductMethod::OwnerPeople => None,
            ProductMethod::ChannelList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetCoordinator => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetDefaults => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetHome => None,
            ProductMethod::ChannelFolderPack => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelFolderRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelIcon => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelFolderSeed => None,
            ProductMethod::ReplyStyleRead => None,
            ProductMethod::ReplyStyleSet => None,
            ProductMethod::ConversationSubscribeEvents => None,
            ProductMethod::ConversationReadEarlier => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Chats,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ConversationWhoami => None,
            ProductMethod::ConversationReadTranscript => None,
            ProductMethod::ConversationSearchTranscript => None,
            ProductMethod::ConversationReadAttachment => None,
            ProductMethod::ConversationPeek => None,
            ProductMethod::ConversationSetModel => None,
            ProductMethod::ConversationSwitchAgent => None,
            ProductMethod::ConversationStartFresh => None,
            ProductMethod::ConversationFork => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::VaultStatus => None,
            ProductMethod::VaultSetup => None,
            ProductMethod::VaultUnlock => None,
            ProductMethod::VaultChangePassphrase => None,
            ProductMethod::VaultMakeRecoveryCode => None,
            ProductMethod::VaultConfirmRecoveryCode => None,
            ProductMethod::VaultUnlockWithRecoveryCode => None,
            ProductMethod::VaultLock => None,
            ProductMethod::BoatStatus => None,
            ProductMethod::BoatSave => None,
            ProductMethod::BoatSignIn => None,
            ProductMethod::BoatCancelSignIn => None,
            ProductMethod::BoatDisconnect => None,
            ProductMethod::Agent37Status => None,
            ProductMethod::Agent37Save => None,
            ProductMethod::Agent37Disconnect => None,
            ProductMethod::CloudRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudChoose => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::PreviewOpen => None,
            ProductMethod::CloudAwsProfiles => None,
            ProductMethod::CloudAwsBegin => None,
            ProductMethod::CloudAwsRead => None,
            ProductMethod::CloudAwsPlan => None,
            ProductMethod::CloudAwsBack => None,
            ProductMethod::CloudAwsApprove => None,
            ProductMethod::CloudAwsRemove => None,
            ProductMethod::CloudAwsAgain => None,
            ProductMethod::CloudAwsClose => None,
            ProductMethod::CloudAwsGateway => None,
            ProductMethod::CloudBoxesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesCreate => None,
            ProductMethod::CloudBoxesEnsure => None,
            ProductMethod::CloudBoxesWake => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesSleep => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ConversationWebhookCursor => None,
            ProductMethod::ConversationWebhookReset => None,
            ProductMethod::ConversationResetSandbox => None,
            ProductMethod::VoiceStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceSaveKey => None,
            ProductMethod::VoiceForgetKey => None,
            ProductMethod::VoiceStartCall => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceRead => None,
            ProductMethod::VoiceRenewCall => None,
            ProductMethod::VoiceEndCall => None,
            ProductMethod::TerminalOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalAttach => None,
            ProductMethod::TerminalFocus => None,
            ProductMethod::TerminalFit => None,
            ProductMethod::TerminalDetach => None,
            ProductMethod::TerminalInput => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalHistory => None,
            ProductMethod::TerminalRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalClose => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalResumeSettings => None,
            ProductMethod::TerminalSetResumeSettings => None,
            ProductMethod::TerminalForgetSaved => None,
            ProductMethod::IssueCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueSlot => None,
            ProductMethod::IssueSlotCall => None,
            ProductMethod::IssueSlotClose => None,
            ProductMethod::IssueReadText => None,
            ProductMethod::IssueUpdate => None,
            ProductMethod::IssueSetStatus => None,
            ProductMethod::IssueHandOff => None,
            ProductMethod::IssueSetHelper => None,
            ProductMethod::IssueComment => None,
            ProductMethod::IssueLinkExternal => None,
            ProductMethod::ChangesRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesFile => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesGuideRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesGuideSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueReadSource => None,
            ProductMethod::IssueSetSource => None,
            ProductMethod::IssueSync => None,
            ProductMethod::IssueReadGithub => None,
            ProductMethod::IssueFollow => None,
            ProductMethod::IssueChildren => None,
            ProductMethod::ShareGrant => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareRevoke => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareReceived => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ShareChats => None,
            ProductMethod::ShareCandidates => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::OrgKeys => None,
            ProductMethod::OrgAttestGateway => None,
            ProductMethod::OrgAttestSession => None,
            ProductMethod::ShareOffer => None,
            ProductMethod::ShareOfferRevoke => None,
            ProductMethod::ShareOffers => None,
            ProductMethod::OrgLink => None,
            ProductMethod::OrgGatewayProof => None,
            ProductMethod::OrgUnlink => None,
            ProductMethod::EnterpriseStatus => None,
            ProductMethod::EnterpriseLeave => None,
            ProductMethod::EnterpriseInspectInvite => None,
            ProductMethod::EnterpriseJoin => None,
            ProductMethod::EnterpriseRepin => None,
            ProductMethod::EnterpriseInvites => None,
            ProductMethod::EnterprisePrepareAdmin => None,
            ProductMethod::EnterpriseInvite => None,
            ProductMethod::EnterpriseWithdrawInvite => None,
            ProductMethod::EnterpriseRemoveOrg => None,
            ProductMethod::EnterpriseSetPolicy => None,
            ProductMethod::EnterpriseSetIdentity => None,
            ProductMethod::EnterpriseAdminsSet => None,
            ProductMethod::EnterprisePersonRename => None,
            ProductMethod::EnterprisePersonSuspend => None,
            ProductMethod::EnterprisePersonRemove => None,
            ProductMethod::EnterprisePersonRestore => None,
            ProductMethod::EnterprisePeople => None,
            ProductMethod::OrgPolicyGet => None,
            ProductMethod::OrgPolicySet => None,
            ProductMethod::DirectorySearch => None,
            ProductMethod::DirectoryTeams => None,
            ProductMethod::OrgLinkStatus => None,
            ProductMethod::GuestRefresh => None,
            ProductMethod::GuestKey => None,
            ProductMethod::GuestDial => None,
            ProductMethod::GuestHangUp => None,
            ProductMethod::VisitorStatement => None,
            ProductMethod::BudgetList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ModelUsageList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::UsageSummary => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ModelAccountGet => None,
            ProductMethod::ModelAccountSetKey => None,
            ProductMethod::ModelAccountClearKey => None,
            ProductMethod::ProfileList => None,
            ProductMethod::ProfileSave => None,
            ProductMethod::ProfileRemove => None,
            ProductMethod::ProfileAttachConnector => None,
            ProductMethod::ProfileDetachConnector => None,
            ProductMethod::ConnectorList => None,
            ProductMethod::ConnectorCreate => None,
            ProductMethod::ConnectorRemove => None,
            ProductMethod::ConversationSetProfile => None,
            ProductMethod::ConnectorAuthorize => None,
            ProductMethod::ConnectorRevoke => None,
            ProductMethod::GithubAppRead => None,
            ProductMethod::GithubAppRegister => None,
            ProductMethod::NessaCloudStatus => None,
            ProductMethod::NessaCloudSignIn => None,
            ProductMethod::NessaCloudCancelSignIn => None,
            ProductMethod::NessaCloudDisconnect => None,
            ProductMethod::NessaCloudHooksList => None,
            ProductMethod::NessaCloudHooksCreate => None,
            ProductMethod::NessaCloudHooksSetSigningSecret => None,
            ProductMethod::NessaCloudHooksRevoke => None,
            ProductMethod::NessaCloudHooksDeadLetters => None,
            ProductMethod::NessaCloudHooksDismissDeadLetter => None,
            ProductMethod::ArtifactCreate => None,
            ProductMethod::ArtifactRename => None,
            ProductMethod::ArtifactMove => None,
            ProductMethod::ArtifactDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactChats => None,
            ProductMethod::ArtifactLink => None,
            ProductMethod::ArtifactUnlink => None,
            ProductMethod::ArtifactFollow => None,
            ProductMethod::FolderList => None,
            ProductMethod::FolderCreate => None,
            ProductMethod::FolderRename => None,
            ProductMethod::FolderMove => None,
            ProductMethod::FolderDelete => None,
            ProductMethod::DocJoin => None,
            ProductMethod::DocKeep => None,
            ProductMethod::DocPersonKey => None,
            ProductMethod::DocPart => None,
            ProductMethod::DocChange => None,
            ProductMethod::DocPresence => None,
            ProductMethod::DocDone => None,
            ProductMethod::DocLeave => None,
            ProductMethod::PageList => None,
            ProductMethod::PageFind => None,
            ProductMethod::PageRead => None,
            ProductMethod::PageReleases => None,
            ProductMethod::PageSaves => None,
            ProductMethod::PageVisits => None,
            ProductMethod::PagePublish => None,
            ProductMethod::PageRestore => None,
            ProductMethod::PageRestoreSave => None,
            ProductMethod::PageSetAccess => None,
            ProductMethod::PageReplaceLink => None,
            ProductMethod::PageSetOptions => None,
            ProductMethod::PageSetLive => None,
            ProductMethod::PageSetServerUnlock => None,
            ProductMethod::PageTakeDown => None,
            ProductMethod::PageDelete => None,
            ProductMethod::PageInvite => None,
            ProductMethod::PageSetRole => None,
            ProductMethod::PageRemovePerson => None,
            ProductMethod::PagePublishDraft => None,
            ProductMethod::PageCloseDraft => None,
            ProductMethod::PagePeople => None,
            ProductMethod::PageCopy => None,
            ProductMethod::PageCheckOut => None,
            ProductMethod::PageStanding => None,
            ProductMethod::CopiesStatus => None,
            ProductMethod::CopiesSet => None,
            ProductMethod::CopiesSetArtifact => None,
            ProductMethod::CopiesComputers => None,
            ProductMethod::CopiesList => None,
            ProductMethod::CopiesFind => None,
            ProductMethod::CopiesRead => None,
            ProductMethod::AccountKeyStatus => None,
            ProductMethod::AccountKeyCreate => None,
            ProductMethod::AccountKeyRequestApproval => None,
            ProductMethod::AccountKeyConfirmRequest => None,
            ProductMethod::AccountKeyCancelRequest => None,
            ProductMethod::AccountKeyApprovals => None,
            ProductMethod::AccountKeyApprove => None,
            ProductMethod::AccountKeyDeny => None,
            ProductMethod::AccountKeyRecover => None,
            ProductMethod::AccountKeyDevices => None,
            ProductMethod::AccountKeyRemoveDevice => None,
            ProductMethod::AccountKeyReplaceCode => None,
            ProductMethod::AccountKeyAcceptReplaced => None,
            ProductMethod::AccountKeySetServerAccess => None,
            ProductMethod::AccountKeyUnlocks => None,
            ProductMethod::NessaCloudUsage => None,
            ProductMethod::ComputeAccounts => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeConnect => None,
            ProductMethod::ComputeDisconnect => None,
            ProductMethod::ComputePrices => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeOffers => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroups => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroup => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeAddresses => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeRun => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStartJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeReadJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStopJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
        }
    }

    /// Whether a guest session may call the method (manifest `guest: true`):
    /// a teammate from another gateway, who reaches work here only through
    /// a share, so the work's own admission still decides each call.
    pub const fn guest(self) -> bool {
        match self {
            ProductMethod::SessionAuthenticate => false,
            ProductMethod::AuthSession => false,
            ProductMethod::SessionRefresh => false,
            ProductMethod::ServerHealth => false,
            ProductMethod::ServerReach => false,
            ProductMethod::ProvidersCloseIssue => false,
            ProductMethod::ProvidersProbe => false,
            ProductMethod::ServerActivity => false,
            ProductMethod::ServerDrain => false,
            ProductMethod::ServerReopen => false,
            ProductMethod::CredentialIssue => false,
            ProductMethod::CredentialIssueWindow => false,
            ProductMethod::CredentialList => false,
            ProductMethod::CredentialRevoke => false,
            ProductMethod::GroupList => false,
            ProductMethod::GroupMembers => false,
            ProductMethod::GroupCreate => false,
            ProductMethod::PersonRename => false,
            ProductMethod::PersonMembership => false,
            ProductMethod::PersonInvite => false,
            ProductMethod::PersonInvites => false,
            ProductMethod::PersonWithdrawInvite => false,
            ProductMethod::PersonRemove => false,
            ProductMethod::PersonRestore => false,
            ProductMethod::PersonSetRole => false,
            ProductMethod::GroupRename => false,
            ProductMethod::GroupMove => false,
            ProductMethod::GroupDelete => false,
            ProductMethod::GroupAddMember => false,
            ProductMethod::GroupRemoveMember => false,
            ProductMethod::BrowserLoginCode => false,
            ProductMethod::ConversationCreate => false,
            ProductMethod::ConversationRead => true,
            ProductMethod::ConversationRecordsHead => false,
            ProductMethod::ConversationRecordsPage => false,
            ProductMethod::ConversationList => false,
            ProductMethod::ConversationObserve => true,
            ProductMethod::ConversationSend => true,
            ProductMethod::ConversationSteer => true,
            ProductMethod::ConversationRemove => false,
            ProductMethod::ConversationStop => true,
            ProductMethod::ConversationReceipt => true,
            ProductMethod::ConversationMessage => true,
            ProductMethod::ConversationMessageStatus => true,
            ProductMethod::ConversationAnswer => true,
            ProductMethod::ConversationPermissionReview => true,
            ProductMethod::ConversationQuestionReview => true,
            ProductMethod::ConversationAnswerQuestion => true,
            ProductMethod::ConversationCancel => false,
            ProductMethod::ConversationClose => false,
            ProductMethod::ConversationArchive => false,
            ProductMethod::ConversationUnarchive => false,
            ProductMethod::ConversationRename => false,
            ProductMethod::ConversationDecisions => true,
            ProductMethod::ConversationPauseAutoPick => false,
            ProductMethod::DecisionExplain => false,
            ProductMethod::DecisionLog => false,
            ProductMethod::DecisionOverview => false,
            ProductMethod::DecisionHelperSettings => false,
            ProductMethod::DecisionSetHelper => false,
            ProductMethod::DecisionHelperQueue => false,
            ProductMethod::DecisionShowAnyway => false,
            ProductMethod::DecisionForgetNote => false,
            ProductMethod::ProjectRules => false,
            ProductMethod::RuleChange => false,
            ProductMethod::ConversationDelete => false,
            ProductMethod::ConversationReorder => false,
            ProductMethod::ArtifactRead => true,
            ProductMethod::ArtifactGet => true,
            ProductMethod::ArtifactVersions => true,
            ProductMethod::ArtifactLibrary => false,
            ProductMethod::ArtifactOpened => false,
            ProductMethod::ArtifactRevise => false,
            ProductMethod::ArtifactSave => false,
            ProductMethod::TabOpen => false,
            ProductMethod::RecordList => false,
            ProductMethod::RecordRead => false,
            ProductMethod::RecordWrite => false,
            ProductMethod::RecordDelete => false,
            ProductMethod::ReferenceOpen => false,
            ProductMethod::ArtifactComments => true,
            ProductMethod::ArtifactReplies => true,
            ProductMethod::ArtifactComment => true,
            ProductMethod::ArtifactReply => true,
            ProductMethod::ArtifactResolve => true,
            ProductMethod::AttachmentBegin => false,
            ProductMethod::AttachmentWrite => false,
            ProductMethod::AgentAccountList => false,
            ProductMethod::AgentAccountAdd => false,
            ProductMethod::AgentAccountRename => false,
            ProductMethod::AgentAccountSetDefault => false,
            ProductMethod::AgentAccountSetKey => false,
            ProductMethod::AgentAccountRemove => false,
            ProductMethod::AgentAccountSignInCommand => false,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsDescribe => false,
            ProductMethod::AgentsApplyLaunchSources => false,
            ProductMethod::AgentsSetLaunchSource => false,
            ProductMethod::AgentsSetNativeHooks => false,
            ProductMethod::AgentsFollow => false,
            ProductMethod::FollowsStop => true,
            ProductMethod::AgentsRuntimeStatus => false,
            ProductMethod::AgentsRecheckRuntimes => false,
            ProductMethod::AgentsSetExecutablePath => false,
            ProductMethod::AgentsSetEnabled => false,
            ProductMethod::ConversationSetApprovalMode => false,
            ProductMethod::ConversationSetUsageLimitAutoContinue => false,
            ProductMethod::ConversationCatalogueHead => false,
            ProductMethod::ConversationCatalogueManifest => false,
            ProductMethod::ConversationCatalogueResolve => false,
            ProductMethod::McpCallTool => false,
            ProductMethod::McpReadResource => false,
            ProductMethod::McpReleaseApp => false,
            ProductMethod::McpSendMessage => false,
            ProductMethod::McpUpdateModelContext => false,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => false,
            ProductMethod::McpServersRemove => false,
            ProductMethod::McpServersInspect => false,
            ProductMethod::McpServersAuthorize => false,
            ProductMethod::McpServersRevoke => false,
            ProductMethod::AppsTrusted => false,
            ProductMethod::AppsUntrust => false,
            ProductMethod::AppsStarter => false,
            ProductMethod::AppsReview => false,
            ProductMethod::AppsInstall => false,
            ProductMethod::AppsUpdate => false,
            ProductMethod::AppsInstalled => false,
            ProductMethod::AppsRead => false,
            ProductMethod::AppsCatalogue => false,
            ProductMethod::AppsCatalogueRead => false,
            ProductMethod::AppsUninstall => false,
            ProductMethod::AppsApproveVersion => false,
            ProductMethod::AppsBlockSource => false,
            ProductMethod::AppsSetMounted => false,
            ProductMethod::AppsPermissions => false,
            ProductMethod::AppsSetPermission => false,
            ProductMethod::AppsIssueCredential => false,
            ProductMethod::AppsRevokeCredentials => false,
            ProductMethod::AppsStop => false,
            ProductMethod::AppsTransferBegin => false,
            ProductMethod::AppsTransferWrite => false,
            ProductMethod::AppsTransferRead => false,
            ProductMethod::PhoneEndpoint => false,
            ProductMethod::PhoneAuthorize => false,
            ProductMethod::PhoneStatus => false,
            ProductMethod::PairingCreate => false,
            ProductMethod::PairingPending => false,
            ProductMethod::PairingStatus => false,
            ProductMethod::PairingApprove => false,
            ProductMethod::PairingDeny => false,
            ProductMethod::PairingCancel => false,
            ProductMethod::PairingSetLinking => false,
            ProductMethod::PairingSetTunnel => false,
            ProductMethod::PairingTunnel => false,
            ProductMethod::GithubLiveEvents => false,
            ProductMethod::GithubStatus => false,
            ProductMethod::GithubConnect => false,
            ProductMethod::DevicesList => false,
            ProductMethod::GithubCancel => false,
            ProductMethod::GithubDisconnect => false,
            ProductMethod::GithubRepositories => false,
            ProductMethod::GithubFeed => false,
            ProductMethod::GithubComments => false,
            ProductMethod::GithubAddComment => false,
            ProductMethod::GithubReactComment => false,
            ProductMethod::GithubUnreactComment => false,
            ProductMethod::PeerEnroll => false,
            ProductMethod::PeerList => false,
            ProductMethod::PeerForget => false,
            ProductMethod::PeerRelay => false,
            ProductMethod::PeerFollow => false,
            ProductMethod::RemoteList => false,
            ProductMethod::RemoteAdd => false,
            ProductMethod::RemoteRemove => false,
            ProductMethod::RemoteCredential => false,
            ProductMethod::GrantsSubscribe => false,
            ProductMethod::GrantsPage => false,
            ProductMethod::GrantsUnsubscribe => false,
            ProductMethod::ConversationSubscribe => true,
            ProductMethod::ConversationSubscribeList => false,
            ProductMethod::ConversationUnsubscribe => true,
            ProductMethod::ConversationShare => false,
            ProductMethod::ConversationUnshare => false,
            ProductMethod::ConversationShares => false,
            ProductMethod::DirectoryShare => false,
            ProductMethod::DirectoryRevoke => false,
            ProductMethod::DirectoryGrants => false,
            ProductMethod::ConversationPermissionRules => false,
            ProductMethod::ConversationRevokePermissionRule => false,
            ProductMethod::WorkspacePublish => false,
            ProductMethod::WorkspaceAnswer => false,
            ProductMethod::WorkspaceRead => false,
            ProductMethod::WorkspaceArrange => false,
            ProductMethod::WorkspaceClosePane => false,
            ProductMethod::ChannelCreate => false,
            ProductMethod::OwnerTransfer => false,
            ProductMethod::OwnerChoices => false,
            ProductMethod::OwnerPeople => false,
            ProductMethod::ChannelList => false,
            ProductMethod::ChannelSetCoordinator => false,
            ProductMethod::ChannelSetDefaults => false,
            ProductMethod::ChannelSetHome => false,
            ProductMethod::ChannelFolderPack => false,
            ProductMethod::ChannelFolderRead => false,
            ProductMethod::ChannelIcon => false,
            ProductMethod::ChannelFolderSeed => false,
            ProductMethod::ReplyStyleRead => false,
            ProductMethod::ReplyStyleSet => false,
            ProductMethod::ConversationSubscribeEvents => true,
            ProductMethod::ConversationReadEarlier => true,
            ProductMethod::ConversationWhoami => false,
            ProductMethod::ConversationReadTranscript => false,
            ProductMethod::ConversationSearchTranscript => false,
            ProductMethod::ConversationReadAttachment => false,
            ProductMethod::ConversationPeek => true,
            ProductMethod::ConversationSetModel => false,
            ProductMethod::ConversationSwitchAgent => false,
            ProductMethod::ConversationStartFresh => false,
            ProductMethod::ConversationFork => false,
            ProductMethod::VaultStatus => false,
            ProductMethod::VaultSetup => false,
            ProductMethod::VaultUnlock => false,
            ProductMethod::VaultChangePassphrase => false,
            ProductMethod::VaultMakeRecoveryCode => false,
            ProductMethod::VaultConfirmRecoveryCode => false,
            ProductMethod::VaultUnlockWithRecoveryCode => false,
            ProductMethod::VaultLock => false,
            ProductMethod::BoatStatus => false,
            ProductMethod::BoatSave => false,
            ProductMethod::BoatSignIn => false,
            ProductMethod::BoatCancelSignIn => false,
            ProductMethod::BoatDisconnect => false,
            ProductMethod::Agent37Status => false,
            ProductMethod::Agent37Save => false,
            ProductMethod::Agent37Disconnect => false,
            ProductMethod::CloudRead => false,
            ProductMethod::CloudChoose => false,
            ProductMethod::PreviewOpen => false,
            ProductMethod::CloudAwsProfiles => false,
            ProductMethod::CloudAwsBegin => false,
            ProductMethod::CloudAwsRead => false,
            ProductMethod::CloudAwsPlan => false,
            ProductMethod::CloudAwsBack => false,
            ProductMethod::CloudAwsApprove => false,
            ProductMethod::CloudAwsRemove => false,
            ProductMethod::CloudAwsAgain => false,
            ProductMethod::CloudAwsClose => false,
            ProductMethod::CloudAwsGateway => false,
            ProductMethod::CloudBoxesList => false,
            ProductMethod::CloudBoxesCreate => false,
            ProductMethod::CloudBoxesEnsure => false,
            ProductMethod::CloudBoxesWake => false,
            ProductMethod::CloudBoxesSleep => false,
            ProductMethod::CloudBoxesRename => false,
            ProductMethod::CloudBoxesDelete => false,
            ProductMethod::ConversationWebhookCursor => false,
            ProductMethod::ConversationWebhookReset => false,
            ProductMethod::ConversationResetSandbox => false,
            ProductMethod::VoiceStatus => false,
            ProductMethod::VoiceSaveKey => false,
            ProductMethod::VoiceForgetKey => false,
            ProductMethod::VoiceStartCall => false,
            ProductMethod::VoiceRead => false,
            ProductMethod::VoiceRenewCall => false,
            ProductMethod::VoiceEndCall => false,
            ProductMethod::TerminalOpen => false,
            ProductMethod::TerminalList => false,
            ProductMethod::TerminalAttach => false,
            ProductMethod::TerminalFocus => false,
            ProductMethod::TerminalFit => false,
            ProductMethod::TerminalDetach => false,
            ProductMethod::TerminalInput => false,
            ProductMethod::TerminalHistory => false,
            ProductMethod::TerminalRead => false,
            ProductMethod::TerminalClose => false,
            ProductMethod::TerminalRename => false,
            ProductMethod::TerminalResumeSettings => false,
            ProductMethod::TerminalSetResumeSettings => false,
            ProductMethod::TerminalForgetSaved => false,
            ProductMethod::IssueCreate => false,
            ProductMethod::IssueList => true,
            ProductMethod::IssueRead => true,
            ProductMethod::IssueSlot => false,
            ProductMethod::IssueSlotCall => false,
            ProductMethod::IssueSlotClose => false,
            ProductMethod::IssueReadText => true,
            ProductMethod::IssueUpdate => false,
            ProductMethod::IssueSetStatus => false,
            ProductMethod::IssueHandOff => false,
            ProductMethod::IssueSetHelper => false,
            ProductMethod::IssueComment => true,
            ProductMethod::IssueLinkExternal => false,
            ProductMethod::ChangesRead => false,
            ProductMethod::ChangesFile => false,
            ProductMethod::ChangesGuideRead => false,
            ProductMethod::ChangesGuideSet => false,
            ProductMethod::IssueReadSource => false,
            ProductMethod::IssueSetSource => false,
            ProductMethod::IssueSync => false,
            ProductMethod::IssueReadGithub => false,
            ProductMethod::IssueFollow => true,
            ProductMethod::IssueChildren => true,
            ProductMethod::ShareGrant => false,
            ProductMethod::ShareRevoke => false,
            ProductMethod::ShareList => false,
            ProductMethod::ShareReceived => true,
            ProductMethod::ShareChats => true,
            ProductMethod::ShareCandidates => false,
            ProductMethod::OrgKeys => false,
            ProductMethod::OrgAttestGateway => false,
            ProductMethod::OrgAttestSession => false,
            ProductMethod::ShareOffer => false,
            ProductMethod::ShareOfferRevoke => false,
            ProductMethod::ShareOffers => false,
            ProductMethod::OrgLink => false,
            ProductMethod::OrgGatewayProof => false,
            ProductMethod::OrgUnlink => false,
            ProductMethod::EnterpriseStatus => false,
            ProductMethod::EnterpriseLeave => false,
            ProductMethod::EnterpriseInspectInvite => false,
            ProductMethod::EnterpriseJoin => false,
            ProductMethod::EnterpriseRepin => false,
            ProductMethod::EnterpriseInvites => false,
            ProductMethod::EnterprisePrepareAdmin => false,
            ProductMethod::EnterpriseInvite => false,
            ProductMethod::EnterpriseWithdrawInvite => false,
            ProductMethod::EnterpriseRemoveOrg => false,
            ProductMethod::EnterpriseSetPolicy => false,
            ProductMethod::EnterpriseSetIdentity => false,
            ProductMethod::EnterpriseAdminsSet => false,
            ProductMethod::EnterprisePersonRename => false,
            ProductMethod::EnterprisePersonSuspend => false,
            ProductMethod::EnterprisePersonRemove => false,
            ProductMethod::EnterprisePersonRestore => false,
            ProductMethod::EnterprisePeople => false,
            ProductMethod::OrgPolicyGet => false,
            ProductMethod::OrgPolicySet => false,
            ProductMethod::DirectorySearch => false,
            ProductMethod::DirectoryTeams => false,
            ProductMethod::OrgLinkStatus => false,
            ProductMethod::GuestRefresh => true,
            ProductMethod::GuestKey => false,
            ProductMethod::GuestDial => false,
            ProductMethod::GuestHangUp => false,
            ProductMethod::VisitorStatement => false,
            ProductMethod::BudgetList => false,
            ProductMethod::BudgetSet => false,
            ProductMethod::BudgetRemove => false,
            ProductMethod::ModelUsageList => false,
            ProductMethod::UsageSummary => false,
            ProductMethod::ModelAccountGet => false,
            ProductMethod::ModelAccountSetKey => false,
            ProductMethod::ModelAccountClearKey => false,
            ProductMethod::ProfileList => false,
            ProductMethod::ProfileSave => false,
            ProductMethod::ProfileRemove => false,
            ProductMethod::ProfileAttachConnector => false,
            ProductMethod::ProfileDetachConnector => false,
            ProductMethod::ConnectorList => false,
            ProductMethod::ConnectorCreate => false,
            ProductMethod::ConnectorRemove => false,
            ProductMethod::ConversationSetProfile => false,
            ProductMethod::ConnectorAuthorize => false,
            ProductMethod::ConnectorRevoke => false,
            ProductMethod::GithubAppRead => false,
            ProductMethod::GithubAppRegister => false,
            ProductMethod::NessaCloudStatus => false,
            ProductMethod::NessaCloudSignIn => false,
            ProductMethod::NessaCloudCancelSignIn => false,
            ProductMethod::NessaCloudDisconnect => false,
            ProductMethod::NessaCloudHooksList => false,
            ProductMethod::NessaCloudHooksCreate => false,
            ProductMethod::NessaCloudHooksSetSigningSecret => false,
            ProductMethod::NessaCloudHooksRevoke => false,
            ProductMethod::NessaCloudHooksDeadLetters => false,
            ProductMethod::NessaCloudHooksDismissDeadLetter => false,
            ProductMethod::ArtifactCreate => false,
            ProductMethod::ArtifactRename => false,
            ProductMethod::ArtifactMove => false,
            ProductMethod::ArtifactDelete => false,
            ProductMethod::ArtifactChats => false,
            ProductMethod::ArtifactLink => false,
            ProductMethod::ArtifactUnlink => false,
            ProductMethod::ArtifactFollow => false,
            ProductMethod::FolderList => false,
            ProductMethod::FolderCreate => false,
            ProductMethod::FolderRename => false,
            ProductMethod::FolderMove => false,
            ProductMethod::FolderDelete => false,
            ProductMethod::DocJoin => false,
            ProductMethod::DocKeep => false,
            ProductMethod::DocPersonKey => false,
            ProductMethod::DocPart => false,
            ProductMethod::DocChange => false,
            ProductMethod::DocPresence => false,
            ProductMethod::DocDone => false,
            ProductMethod::DocLeave => false,
            ProductMethod::PageList => false,
            ProductMethod::PageFind => false,
            ProductMethod::PageRead => false,
            ProductMethod::PageReleases => false,
            ProductMethod::PageSaves => false,
            ProductMethod::PageVisits => false,
            ProductMethod::PagePublish => false,
            ProductMethod::PageRestore => false,
            ProductMethod::PageRestoreSave => false,
            ProductMethod::PageSetAccess => false,
            ProductMethod::PageReplaceLink => false,
            ProductMethod::PageSetOptions => false,
            ProductMethod::PageSetLive => false,
            ProductMethod::PageSetServerUnlock => false,
            ProductMethod::PageTakeDown => false,
            ProductMethod::PageDelete => false,
            ProductMethod::PageInvite => false,
            ProductMethod::PageSetRole => false,
            ProductMethod::PageRemovePerson => false,
            ProductMethod::PagePublishDraft => false,
            ProductMethod::PageCloseDraft => false,
            ProductMethod::PagePeople => false,
            ProductMethod::PageCopy => false,
            ProductMethod::PageCheckOut => false,
            ProductMethod::PageStanding => false,
            ProductMethod::CopiesStatus => false,
            ProductMethod::CopiesSet => false,
            ProductMethod::CopiesSetArtifact => false,
            ProductMethod::CopiesComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyStatus => false,
            ProductMethod::AccountKeyCreate => false,
            ProductMethod::AccountKeyRequestApproval => false,
            ProductMethod::AccountKeyConfirmRequest => false,
            ProductMethod::AccountKeyCancelRequest => false,
            ProductMethod::AccountKeyApprovals => false,
            ProductMethod::AccountKeyApprove => false,
            ProductMethod::AccountKeyDeny => false,
            ProductMethod::AccountKeyRecover => false,
            ProductMethod::AccountKeyDevices => false,
            ProductMethod::AccountKeyRemoveDevice => false,
            ProductMethod::AccountKeyReplaceCode => false,
            ProductMethod::AccountKeyAcceptReplaced => false,
            ProductMethod::AccountKeySetServerAccess => false,
            ProductMethod::AccountKeyUnlocks => false,
            ProductMethod::NessaCloudUsage => false,
            ProductMethod::ComputeAccounts => false,
            ProductMethod::ComputeConnect => false,
            ProductMethod::ComputeDisconnect => false,
            ProductMethod::ComputePrices => false,
            ProductMethod::ComputeOffers => false,
            ProductMethod::ComputeGroups => false,
            ProductMethod::ComputeGroup => false,
            ProductMethod::ComputeStart => false,
            ProductMethod::ComputeStop => false,
            ProductMethod::ComputeAddresses => false,
            ProductMethod::ComputeRun => false,
            ProductMethod::ComputeStartJob => false,
            ProductMethod::ComputeReadJob => false,
            ProductMethod::ComputeStopJob => false,
        }
    }

    pub const fn changes(self) -> bool {
        match self {
            ProductMethod::SessionAuthenticate => true,
            ProductMethod::AuthSession => false,
            ProductMethod::SessionRefresh => true,
            ProductMethod::ServerHealth => false,
            ProductMethod::ServerReach => false,
            ProductMethod::ProvidersCloseIssue => true,
            ProductMethod::ProvidersProbe => true,
            ProductMethod::ServerActivity => false,
            ProductMethod::ServerDrain => true,
            ProductMethod::ServerReopen => true,
            ProductMethod::CredentialIssue => true,
            ProductMethod::CredentialIssueWindow => true,
            ProductMethod::CredentialList => false,
            ProductMethod::CredentialRevoke => true,
            ProductMethod::GroupList => false,
            ProductMethod::GroupMembers => false,
            ProductMethod::GroupCreate => true,
            ProductMethod::PersonRename => true,
            ProductMethod::PersonMembership => false,
            ProductMethod::PersonInvite => true,
            ProductMethod::PersonInvites => false,
            ProductMethod::PersonWithdrawInvite => true,
            ProductMethod::PersonRemove => true,
            ProductMethod::PersonRestore => true,
            ProductMethod::PersonSetRole => true,
            ProductMethod::GroupRename => true,
            ProductMethod::GroupMove => true,
            ProductMethod::GroupDelete => true,
            ProductMethod::GroupAddMember => true,
            ProductMethod::GroupRemoveMember => true,
            ProductMethod::BrowserLoginCode => true,
            ProductMethod::ConversationCreate => true,
            ProductMethod::ConversationRead => false,
            ProductMethod::ConversationRecordsHead => false,
            ProductMethod::ConversationRecordsPage => false,
            ProductMethod::ConversationList => false,
            ProductMethod::ConversationObserve => false,
            ProductMethod::ConversationSend => true,
            ProductMethod::ConversationSteer => true,
            ProductMethod::ConversationRemove => true,
            ProductMethod::ConversationStop => true,
            ProductMethod::ConversationReceipt => false,
            ProductMethod::ConversationMessage => true,
            ProductMethod::ConversationMessageStatus => false,
            ProductMethod::ConversationAnswer => true,
            ProductMethod::ConversationPermissionReview => false,
            ProductMethod::ConversationQuestionReview => false,
            ProductMethod::ConversationAnswerQuestion => true,
            ProductMethod::ConversationCancel => true,
            ProductMethod::ConversationClose => true,
            ProductMethod::ConversationArchive => true,
            ProductMethod::ConversationUnarchive => true,
            ProductMethod::ConversationRename => true,
            ProductMethod::ConversationDecisions => false,
            ProductMethod::ConversationPauseAutoPick => true,
            ProductMethod::DecisionExplain => true,
            ProductMethod::DecisionLog => false,
            ProductMethod::DecisionOverview => false,
            ProductMethod::DecisionHelperSettings => false,
            ProductMethod::DecisionSetHelper => true,
            ProductMethod::DecisionHelperQueue => false,
            ProductMethod::DecisionShowAnyway => true,
            ProductMethod::DecisionForgetNote => true,
            ProductMethod::ProjectRules => false,
            ProductMethod::RuleChange => true,
            ProductMethod::ConversationDelete => true,
            ProductMethod::ConversationReorder => true,
            ProductMethod::ArtifactRead => false,
            ProductMethod::ArtifactGet => false,
            ProductMethod::ArtifactVersions => false,
            ProductMethod::ArtifactLibrary => false,
            ProductMethod::ArtifactOpened => true,
            ProductMethod::ArtifactRevise => true,
            ProductMethod::ArtifactSave => true,
            ProductMethod::TabOpen => true,
            ProductMethod::RecordList => false,
            ProductMethod::RecordRead => false,
            ProductMethod::RecordWrite => true,
            ProductMethod::RecordDelete => true,
            ProductMethod::ReferenceOpen => true,
            ProductMethod::ArtifactComments => false,
            ProductMethod::ArtifactReplies => false,
            ProductMethod::ArtifactComment => true,
            ProductMethod::ArtifactReply => true,
            ProductMethod::ArtifactResolve => true,
            ProductMethod::AttachmentBegin => true,
            ProductMethod::AttachmentWrite => true,
            ProductMethod::AgentAccountList => false,
            ProductMethod::AgentAccountAdd => true,
            ProductMethod::AgentAccountRename => true,
            ProductMethod::AgentAccountSetDefault => true,
            ProductMethod::AgentAccountSetKey => true,
            ProductMethod::AgentAccountRemove => true,
            ProductMethod::AgentAccountSignInCommand => false,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsDescribe => false,
            ProductMethod::AgentsApplyLaunchSources => true,
            ProductMethod::AgentsSetLaunchSource => true,
            ProductMethod::AgentsSetNativeHooks => true,
            ProductMethod::AgentsFollow => false,
            ProductMethod::FollowsStop => false,
            ProductMethod::AgentsRuntimeStatus => false,
            ProductMethod::AgentsRecheckRuntimes => true,
            ProductMethod::AgentsSetExecutablePath => true,
            ProductMethod::AgentsSetEnabled => true,
            ProductMethod::ConversationSetApprovalMode => true,
            ProductMethod::ConversationSetUsageLimitAutoContinue => true,
            ProductMethod::ConversationCatalogueHead => false,
            ProductMethod::ConversationCatalogueManifest => false,
            ProductMethod::ConversationCatalogueResolve => false,
            ProductMethod::McpCallTool => true,
            ProductMethod::McpReadResource => true,
            ProductMethod::McpReleaseApp => true,
            ProductMethod::McpSendMessage => true,
            ProductMethod::McpUpdateModelContext => true,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => true,
            ProductMethod::McpServersRemove => true,
            ProductMethod::McpServersInspect => true,
            ProductMethod::McpServersAuthorize => true,
            ProductMethod::McpServersRevoke => true,
            ProductMethod::AppsTrusted => false,
            ProductMethod::AppsUntrust => true,
            ProductMethod::AppsStarter => false,
            ProductMethod::AppsReview => false,
            ProductMethod::AppsInstall => true,
            ProductMethod::AppsUpdate => true,
            ProductMethod::AppsInstalled => false,
            ProductMethod::AppsRead => false,
            ProductMethod::AppsCatalogue => false,
            ProductMethod::AppsCatalogueRead => false,
            ProductMethod::AppsUninstall => true,
            ProductMethod::AppsApproveVersion => true,
            ProductMethod::AppsBlockSource => true,
            ProductMethod::AppsSetMounted => true,
            ProductMethod::AppsPermissions => false,
            ProductMethod::AppsSetPermission => true,
            ProductMethod::AppsIssueCredential => true,
            ProductMethod::AppsRevokeCredentials => true,
            ProductMethod::AppsStop => true,
            ProductMethod::AppsTransferBegin => true,
            ProductMethod::AppsTransferWrite => true,
            ProductMethod::AppsTransferRead => true,
            ProductMethod::PhoneEndpoint => false,
            ProductMethod::PhoneAuthorize => true,
            ProductMethod::PhoneStatus => false,
            ProductMethod::PairingCreate => true,
            ProductMethod::PairingPending => false,
            ProductMethod::PairingStatus => false,
            ProductMethod::PairingApprove => true,
            ProductMethod::PairingDeny => true,
            ProductMethod::PairingCancel => true,
            ProductMethod::PairingSetLinking => true,
            ProductMethod::PairingSetTunnel => true,
            ProductMethod::PairingTunnel => false,
            ProductMethod::GithubLiveEvents => true,
            ProductMethod::GithubStatus => false,
            ProductMethod::GithubConnect => true,
            ProductMethod::DevicesList => false,
            ProductMethod::GithubCancel => true,
            ProductMethod::GithubDisconnect => true,
            ProductMethod::GithubRepositories => false,
            ProductMethod::GithubFeed => false,
            ProductMethod::GithubComments => false,
            ProductMethod::GithubAddComment => true,
            ProductMethod::GithubReactComment => true,
            ProductMethod::GithubUnreactComment => true,
            ProductMethod::PeerEnroll => true,
            ProductMethod::PeerList => false,
            ProductMethod::PeerForget => true,
            ProductMethod::PeerRelay => true,
            ProductMethod::PeerFollow => true,
            ProductMethod::RemoteList => false,
            ProductMethod::RemoteAdd => true,
            ProductMethod::RemoteRemove => true,
            ProductMethod::RemoteCredential => true,
            ProductMethod::GrantsSubscribe => false,
            ProductMethod::GrantsPage => false,
            ProductMethod::GrantsUnsubscribe => false,
            ProductMethod::ConversationSubscribe => false,
            ProductMethod::ConversationSubscribeList => false,
            ProductMethod::ConversationUnsubscribe => false,
            ProductMethod::ConversationShare => true,
            ProductMethod::ConversationUnshare => true,
            ProductMethod::ConversationShares => false,
            ProductMethod::DirectoryShare => true,
            ProductMethod::DirectoryRevoke => true,
            ProductMethod::DirectoryGrants => false,
            ProductMethod::ConversationPermissionRules => false,
            ProductMethod::ConversationRevokePermissionRule => true,
            ProductMethod::WorkspacePublish => true,
            ProductMethod::WorkspaceAnswer => true,
            ProductMethod::WorkspaceRead => false,
            ProductMethod::WorkspaceArrange => true,
            ProductMethod::WorkspaceClosePane => true,
            ProductMethod::ChannelCreate => true,
            ProductMethod::OwnerTransfer => true,
            ProductMethod::OwnerChoices => false,
            ProductMethod::OwnerPeople => false,
            ProductMethod::ChannelList => false,
            ProductMethod::ChannelSetCoordinator => true,
            ProductMethod::ChannelSetDefaults => true,
            ProductMethod::ChannelSetHome => true,
            ProductMethod::ChannelFolderPack => true,
            ProductMethod::ChannelFolderRead => false,
            ProductMethod::ChannelIcon => false,
            ProductMethod::ChannelFolderSeed => true,
            ProductMethod::ReplyStyleRead => false,
            ProductMethod::ReplyStyleSet => true,
            ProductMethod::ConversationSubscribeEvents => false,
            ProductMethod::ConversationReadEarlier => false,
            ProductMethod::ConversationWhoami => false,
            ProductMethod::ConversationReadTranscript => false,
            ProductMethod::ConversationSearchTranscript => false,
            ProductMethod::ConversationReadAttachment => false,
            ProductMethod::ConversationPeek => false,
            ProductMethod::ConversationSetModel => true,
            ProductMethod::ConversationSwitchAgent => true,
            ProductMethod::ConversationStartFresh => true,
            ProductMethod::ConversationFork => true,
            ProductMethod::VaultStatus => false,
            ProductMethod::VaultSetup => true,
            ProductMethod::VaultUnlock => true,
            ProductMethod::VaultChangePassphrase => true,
            ProductMethod::VaultMakeRecoveryCode => true,
            ProductMethod::VaultConfirmRecoveryCode => true,
            ProductMethod::VaultUnlockWithRecoveryCode => true,
            ProductMethod::VaultLock => true,
            ProductMethod::BoatStatus => false,
            ProductMethod::BoatSave => true,
            ProductMethod::BoatSignIn => true,
            ProductMethod::BoatCancelSignIn => true,
            ProductMethod::BoatDisconnect => true,
            ProductMethod::Agent37Status => false,
            ProductMethod::Agent37Save => true,
            ProductMethod::Agent37Disconnect => true,
            ProductMethod::CloudRead => false,
            ProductMethod::CloudChoose => true,
            ProductMethod::PreviewOpen => true,
            ProductMethod::CloudAwsProfiles => false,
            ProductMethod::CloudAwsBegin => true,
            ProductMethod::CloudAwsRead => false,
            ProductMethod::CloudAwsPlan => true,
            ProductMethod::CloudAwsBack => true,
            ProductMethod::CloudAwsApprove => true,
            ProductMethod::CloudAwsRemove => true,
            ProductMethod::CloudAwsAgain => true,
            ProductMethod::CloudAwsClose => true,
            ProductMethod::CloudAwsGateway => false,
            ProductMethod::CloudBoxesList => false,
            ProductMethod::CloudBoxesCreate => true,
            ProductMethod::CloudBoxesEnsure => true,
            ProductMethod::CloudBoxesWake => true,
            ProductMethod::CloudBoxesSleep => true,
            ProductMethod::CloudBoxesRename => true,
            ProductMethod::CloudBoxesDelete => true,
            ProductMethod::ConversationWebhookCursor => true,
            ProductMethod::ConversationWebhookReset => true,
            ProductMethod::ConversationResetSandbox => true,
            ProductMethod::VoiceStatus => false,
            ProductMethod::VoiceSaveKey => true,
            ProductMethod::VoiceForgetKey => true,
            ProductMethod::VoiceStartCall => true,
            ProductMethod::VoiceRead => false,
            ProductMethod::VoiceRenewCall => true,
            ProductMethod::VoiceEndCall => true,
            ProductMethod::TerminalOpen => true,
            ProductMethod::TerminalList => false,
            ProductMethod::TerminalAttach => true,
            ProductMethod::TerminalFocus => true,
            ProductMethod::TerminalFit => true,
            ProductMethod::TerminalDetach => true,
            ProductMethod::TerminalInput => true,
            ProductMethod::TerminalHistory => false,
            ProductMethod::TerminalRead => false,
            ProductMethod::TerminalClose => true,
            ProductMethod::TerminalRename => true,
            ProductMethod::TerminalResumeSettings => false,
            ProductMethod::TerminalSetResumeSettings => true,
            ProductMethod::TerminalForgetSaved => true,
            ProductMethod::IssueCreate => true,
            ProductMethod::IssueList => false,
            ProductMethod::IssueRead => false,
            ProductMethod::IssueSlot => true,
            ProductMethod::IssueSlotCall => true,
            ProductMethod::IssueSlotClose => true,
            ProductMethod::IssueReadText => false,
            ProductMethod::IssueUpdate => true,
            ProductMethod::IssueSetStatus => true,
            ProductMethod::IssueHandOff => true,
            ProductMethod::IssueSetHelper => true,
            ProductMethod::IssueComment => true,
            ProductMethod::IssueLinkExternal => true,
            ProductMethod::ChangesRead => false,
            ProductMethod::ChangesFile => false,
            ProductMethod::ChangesGuideRead => false,
            ProductMethod::ChangesGuideSet => true,
            ProductMethod::IssueReadSource => false,
            ProductMethod::IssueSetSource => true,
            ProductMethod::IssueSync => true,
            ProductMethod::IssueReadGithub => false,
            ProductMethod::IssueFollow => false,
            ProductMethod::IssueChildren => false,
            ProductMethod::ShareGrant => true,
            ProductMethod::ShareRevoke => true,
            ProductMethod::ShareList => false,
            ProductMethod::ShareReceived => false,
            ProductMethod::ShareChats => false,
            ProductMethod::ShareCandidates => false,
            ProductMethod::OrgKeys => false,
            ProductMethod::OrgAttestGateway => true,
            ProductMethod::OrgAttestSession => true,
            ProductMethod::ShareOffer => true,
            ProductMethod::ShareOfferRevoke => true,
            ProductMethod::ShareOffers => false,
            ProductMethod::OrgLink => true,
            ProductMethod::OrgGatewayProof => false,
            ProductMethod::OrgUnlink => true,
            ProductMethod::EnterpriseStatus => false,
            ProductMethod::EnterpriseLeave => true,
            ProductMethod::EnterpriseInspectInvite => false,
            ProductMethod::EnterpriseJoin => true,
            ProductMethod::EnterpriseRepin => true,
            ProductMethod::EnterpriseInvites => false,
            ProductMethod::EnterprisePrepareAdmin => false,
            ProductMethod::EnterpriseInvite => true,
            ProductMethod::EnterpriseWithdrawInvite => true,
            ProductMethod::EnterpriseRemoveOrg => true,
            ProductMethod::EnterpriseSetPolicy => true,
            ProductMethod::EnterpriseSetIdentity => true,
            ProductMethod::EnterpriseAdminsSet => true,
            ProductMethod::EnterprisePersonRename => true,
            ProductMethod::EnterprisePersonSuspend => true,
            ProductMethod::EnterprisePersonRemove => true,
            ProductMethod::EnterprisePersonRestore => true,
            ProductMethod::EnterprisePeople => false,
            ProductMethod::OrgPolicyGet => false,
            ProductMethod::OrgPolicySet => true,
            ProductMethod::DirectorySearch => false,
            ProductMethod::DirectoryTeams => false,
            ProductMethod::OrgLinkStatus => false,
            ProductMethod::GuestRefresh => true,
            ProductMethod::GuestKey => false,
            ProductMethod::GuestDial => true,
            ProductMethod::GuestHangUp => true,
            ProductMethod::VisitorStatement => true,
            ProductMethod::BudgetList => false,
            ProductMethod::BudgetSet => true,
            ProductMethod::BudgetRemove => true,
            ProductMethod::ModelUsageList => false,
            ProductMethod::UsageSummary => false,
            ProductMethod::ModelAccountGet => false,
            ProductMethod::ModelAccountSetKey => true,
            ProductMethod::ModelAccountClearKey => true,
            ProductMethod::ProfileList => false,
            ProductMethod::ProfileSave => true,
            ProductMethod::ProfileRemove => true,
            ProductMethod::ProfileAttachConnector => true,
            ProductMethod::ProfileDetachConnector => true,
            ProductMethod::ConnectorList => false,
            ProductMethod::ConnectorCreate => true,
            ProductMethod::ConnectorRemove => true,
            ProductMethod::ConversationSetProfile => true,
            ProductMethod::ConnectorAuthorize => true,
            ProductMethod::ConnectorRevoke => true,
            ProductMethod::GithubAppRead => false,
            ProductMethod::GithubAppRegister => true,
            ProductMethod::NessaCloudStatus => false,
            ProductMethod::NessaCloudSignIn => true,
            ProductMethod::NessaCloudCancelSignIn => true,
            ProductMethod::NessaCloudDisconnect => true,
            ProductMethod::NessaCloudHooksList => false,
            ProductMethod::NessaCloudHooksCreate => true,
            ProductMethod::NessaCloudHooksSetSigningSecret => true,
            ProductMethod::NessaCloudHooksRevoke => true,
            ProductMethod::NessaCloudHooksDeadLetters => false,
            ProductMethod::NessaCloudHooksDismissDeadLetter => true,
            ProductMethod::ArtifactCreate => true,
            ProductMethod::ArtifactRename => true,
            ProductMethod::ArtifactMove => true,
            ProductMethod::ArtifactDelete => true,
            ProductMethod::ArtifactChats => false,
            ProductMethod::ArtifactLink => true,
            ProductMethod::ArtifactUnlink => true,
            ProductMethod::ArtifactFollow => false,
            ProductMethod::FolderList => false,
            ProductMethod::FolderCreate => true,
            ProductMethod::FolderRename => true,
            ProductMethod::FolderMove => true,
            ProductMethod::FolderDelete => true,
            ProductMethod::DocJoin => true,
            ProductMethod::DocKeep => true,
            ProductMethod::DocPersonKey => true,
            ProductMethod::DocPart => false,
            ProductMethod::DocChange => true,
            ProductMethod::DocPresence => true,
            ProductMethod::DocDone => true,
            ProductMethod::DocLeave => true,
            ProductMethod::PageList => false,
            ProductMethod::PageFind => false,
            ProductMethod::PageRead => false,
            ProductMethod::PageReleases => false,
            ProductMethod::PageSaves => false,
            ProductMethod::PageVisits => false,
            ProductMethod::PagePublish => true,
            ProductMethod::PageRestore => true,
            ProductMethod::PageRestoreSave => true,
            ProductMethod::PageSetAccess => true,
            ProductMethod::PageReplaceLink => true,
            ProductMethod::PageSetOptions => true,
            ProductMethod::PageSetLive => true,
            ProductMethod::PageSetServerUnlock => true,
            ProductMethod::PageTakeDown => true,
            ProductMethod::PageDelete => true,
            ProductMethod::PageInvite => true,
            ProductMethod::PageSetRole => true,
            ProductMethod::PageRemovePerson => true,
            ProductMethod::PagePublishDraft => true,
            ProductMethod::PageCloseDraft => true,
            ProductMethod::PagePeople => false,
            ProductMethod::PageCopy => true,
            ProductMethod::PageCheckOut => true,
            ProductMethod::PageStanding => false,
            ProductMethod::CopiesStatus => false,
            ProductMethod::CopiesSet => true,
            ProductMethod::CopiesSetArtifact => true,
            ProductMethod::CopiesComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyStatus => false,
            ProductMethod::AccountKeyCreate => true,
            ProductMethod::AccountKeyRequestApproval => true,
            ProductMethod::AccountKeyConfirmRequest => true,
            ProductMethod::AccountKeyCancelRequest => true,
            ProductMethod::AccountKeyApprovals => false,
            ProductMethod::AccountKeyApprove => true,
            ProductMethod::AccountKeyDeny => true,
            ProductMethod::AccountKeyRecover => true,
            ProductMethod::AccountKeyDevices => false,
            ProductMethod::AccountKeyRemoveDevice => true,
            ProductMethod::AccountKeyReplaceCode => true,
            ProductMethod::AccountKeyAcceptReplaced => true,
            ProductMethod::AccountKeySetServerAccess => true,
            ProductMethod::AccountKeyUnlocks => false,
            ProductMethod::NessaCloudUsage => false,
            ProductMethod::ComputeAccounts => false,
            ProductMethod::ComputeConnect => true,
            ProductMethod::ComputeDisconnect => true,
            ProductMethod::ComputePrices => false,
            ProductMethod::ComputeOffers => false,
            ProductMethod::ComputeGroups => false,
            ProductMethod::ComputeGroup => false,
            ProductMethod::ComputeStart => true,
            ProductMethod::ComputeStop => true,
            ProductMethod::ComputeAddresses => false,
            ProductMethod::ComputeRun => true,
            ProductMethod::ComputeStartJob => true,
            ProductMethod::ComputeReadJob => false,
            ProductMethod::ComputeStopJob => true,
        }
    }

    /// The admission lane the method waits in.
    pub const fn lane(self) -> ProductLane {
        match self {
            ProductMethod::SessionAuthenticate => ProductLane::Requests,
            ProductMethod::AuthSession => ProductLane::Requests,
            ProductMethod::SessionRefresh => ProductLane::Requests,
            ProductMethod::ServerHealth => ProductLane::Requests,
            ProductMethod::ServerReach => ProductLane::Requests,
            ProductMethod::ProvidersCloseIssue => ProductLane::Requests,
            ProductMethod::ProvidersProbe => ProductLane::Requests,
            ProductMethod::ServerActivity => ProductLane::Requests,
            ProductMethod::ServerDrain => ProductLane::Requests,
            ProductMethod::ServerReopen => ProductLane::Requests,
            ProductMethod::CredentialIssue => ProductLane::Requests,
            ProductMethod::CredentialIssueWindow => ProductLane::Requests,
            ProductMethod::CredentialList => ProductLane::Requests,
            ProductMethod::CredentialRevoke => ProductLane::Requests,
            ProductMethod::GroupList => ProductLane::Requests,
            ProductMethod::GroupMembers => ProductLane::Requests,
            ProductMethod::GroupCreate => ProductLane::Requests,
            ProductMethod::PersonRename => ProductLane::Requests,
            ProductMethod::PersonMembership => ProductLane::Requests,
            ProductMethod::PersonInvite => ProductLane::Requests,
            ProductMethod::PersonInvites => ProductLane::Requests,
            ProductMethod::PersonWithdrawInvite => ProductLane::Requests,
            ProductMethod::PersonRemove => ProductLane::Requests,
            ProductMethod::PersonRestore => ProductLane::Requests,
            ProductMethod::PersonSetRole => ProductLane::Requests,
            ProductMethod::GroupRename => ProductLane::Requests,
            ProductMethod::GroupMove => ProductLane::Requests,
            ProductMethod::GroupDelete => ProductLane::Requests,
            ProductMethod::GroupAddMember => ProductLane::Requests,
            ProductMethod::GroupRemoveMember => ProductLane::Requests,
            ProductMethod::BrowserLoginCode => ProductLane::Requests,
            ProductMethod::ConversationCreate => ProductLane::Requests,
            ProductMethod::ConversationRead => ProductLane::Requests,
            ProductMethod::ConversationRecordsHead => ProductLane::RecordReads,
            ProductMethod::ConversationRecordsPage => ProductLane::RecordReads,
            ProductMethod::ConversationList => ProductLane::Requests,
            ProductMethod::ConversationObserve => ProductLane::Requests,
            ProductMethod::ConversationSend => ProductLane::Requests,
            ProductMethod::ConversationSteer => ProductLane::Requests,
            ProductMethod::ConversationRemove => ProductLane::Controls,
            ProductMethod::ConversationStop => ProductLane::Controls,
            ProductMethod::ConversationReceipt => ProductLane::Requests,
            ProductMethod::ConversationMessage => ProductLane::Requests,
            ProductMethod::ConversationMessageStatus => ProductLane::Requests,
            ProductMethod::ConversationAnswer => ProductLane::Controls,
            ProductMethod::ConversationPermissionReview => ProductLane::Controls,
            ProductMethod::ConversationQuestionReview => ProductLane::Controls,
            ProductMethod::ConversationAnswerQuestion => ProductLane::Controls,
            ProductMethod::ConversationCancel => ProductLane::Controls,
            ProductMethod::ConversationClose => ProductLane::Controls,
            ProductMethod::ConversationArchive => ProductLane::Controls,
            ProductMethod::ConversationUnarchive => ProductLane::Controls,
            ProductMethod::ConversationRename => ProductLane::Controls,
            ProductMethod::ConversationDecisions => ProductLane::Requests,
            ProductMethod::ConversationPauseAutoPick => ProductLane::Requests,
            ProductMethod::DecisionExplain => ProductLane::Requests,
            ProductMethod::DecisionLog => ProductLane::Requests,
            ProductMethod::DecisionOverview => ProductLane::Requests,
            ProductMethod::DecisionHelperSettings => ProductLane::Requests,
            ProductMethod::DecisionSetHelper => ProductLane::Requests,
            ProductMethod::DecisionHelperQueue => ProductLane::Requests,
            ProductMethod::DecisionShowAnyway => ProductLane::Requests,
            ProductMethod::DecisionForgetNote => ProductLane::Requests,
            ProductMethod::ProjectRules => ProductLane::Requests,
            ProductMethod::RuleChange => ProductLane::Requests,
            ProductMethod::ConversationDelete => ProductLane::Deletions,
            ProductMethod::ConversationReorder => ProductLane::Controls,
            ProductMethod::ArtifactRead => ProductLane::ArtifactReads,
            ProductMethod::ArtifactGet => ProductLane::Requests,
            ProductMethod::ArtifactVersions => ProductLane::Requests,
            ProductMethod::ArtifactLibrary => ProductLane::Requests,
            ProductMethod::ArtifactOpened => ProductLane::Controls,
            ProductMethod::ArtifactRevise => ProductLane::Controls,
            ProductMethod::ArtifactSave => ProductLane::Controls,
            ProductMethod::TabOpen => ProductLane::Controls,
            ProductMethod::RecordList => ProductLane::Controls,
            ProductMethod::RecordRead => ProductLane::Controls,
            ProductMethod::RecordWrite => ProductLane::Controls,
            ProductMethod::RecordDelete => ProductLane::Controls,
            ProductMethod::ReferenceOpen => ProductLane::Controls,
            ProductMethod::ArtifactComments => ProductLane::Requests,
            ProductMethod::ArtifactReplies => ProductLane::Requests,
            ProductMethod::ArtifactComment => ProductLane::Requests,
            ProductMethod::ArtifactReply => ProductLane::Requests,
            ProductMethod::ArtifactResolve => ProductLane::Requests,
            ProductMethod::AttachmentBegin => ProductLane::UploadBegins,
            ProductMethod::AttachmentWrite => ProductLane::Requests,
            ProductMethod::AgentAccountList => ProductLane::Requests,
            ProductMethod::AgentAccountAdd => ProductLane::Requests,
            ProductMethod::AgentAccountRename => ProductLane::Requests,
            ProductMethod::AgentAccountSetDefault => ProductLane::Requests,
            ProductMethod::AgentAccountSetKey => ProductLane::Requests,
            ProductMethod::AgentAccountRemove => ProductLane::Requests,
            ProductMethod::AgentAccountSignInCommand => ProductLane::Requests,
            ProductMethod::AgentsList => ProductLane::Requests,
            ProductMethod::AgentsDescribe => ProductLane::Requests,
            ProductMethod::AgentsApplyLaunchSources => ProductLane::Requests,
            ProductMethod::AgentsSetLaunchSource => ProductLane::Requests,
            ProductMethod::AgentsSetNativeHooks => ProductLane::Requests,
            ProductMethod::AgentsFollow => ProductLane::Requests,
            ProductMethod::FollowsStop => ProductLane::Requests,
            ProductMethod::AgentsRuntimeStatus => ProductLane::Requests,
            ProductMethod::AgentsRecheckRuntimes => ProductLane::Requests,
            ProductMethod::AgentsSetExecutablePath => ProductLane::Requests,
            ProductMethod::AgentsSetEnabled => ProductLane::Requests,
            ProductMethod::ConversationSetApprovalMode => ProductLane::Requests,
            ProductMethod::ConversationSetUsageLimitAutoContinue => ProductLane::Requests,
            ProductMethod::ConversationCatalogueHead => ProductLane::RecordReads,
            ProductMethod::ConversationCatalogueManifest => ProductLane::RecordReads,
            ProductMethod::ConversationCatalogueResolve => ProductLane::RecordReads,
            ProductMethod::McpCallTool => ProductLane::AppCalls,
            ProductMethod::McpReadResource => ProductLane::AppCalls,
            ProductMethod::McpReleaseApp => ProductLane::Controls,
            ProductMethod::McpSendMessage => ProductLane::AppCalls,
            ProductMethod::McpUpdateModelContext => ProductLane::AppCalls,
            ProductMethod::McpServersList => ProductLane::Requests,
            ProductMethod::McpServersSave => ProductLane::Requests,
            ProductMethod::McpServersRemove => ProductLane::Requests,
            ProductMethod::McpServersInspect => ProductLane::Requests,
            ProductMethod::McpServersAuthorize => ProductLane::Requests,
            ProductMethod::McpServersRevoke => ProductLane::Requests,
            ProductMethod::AppsTrusted => ProductLane::Requests,
            ProductMethod::AppsUntrust => ProductLane::Requests,
            ProductMethod::AppsStarter => ProductLane::Requests,
            ProductMethod::AppsReview => ProductLane::Requests,
            ProductMethod::AppsInstall => ProductLane::Requests,
            ProductMethod::AppsUpdate => ProductLane::Requests,
            ProductMethod::AppsInstalled => ProductLane::Requests,
            ProductMethod::AppsRead => ProductLane::Requests,
            ProductMethod::AppsCatalogue => ProductLane::Requests,
            ProductMethod::AppsCatalogueRead => ProductLane::Requests,
            ProductMethod::AppsUninstall => ProductLane::Requests,
            ProductMethod::AppsApproveVersion => ProductLane::Requests,
            ProductMethod::AppsBlockSource => ProductLane::Requests,
            ProductMethod::AppsSetMounted => ProductLane::Requests,
            ProductMethod::AppsPermissions => ProductLane::Requests,
            ProductMethod::AppsSetPermission => ProductLane::Requests,
            ProductMethod::AppsIssueCredential => ProductLane::Requests,
            ProductMethod::AppsRevokeCredentials => ProductLane::Requests,
            ProductMethod::AppsStop => ProductLane::Requests,
            ProductMethod::AppsTransferBegin => ProductLane::Requests,
            ProductMethod::AppsTransferWrite => ProductLane::Requests,
            ProductMethod::AppsTransferRead => ProductLane::Requests,
            ProductMethod::PhoneEndpoint => ProductLane::Requests,
            ProductMethod::PhoneAuthorize => ProductLane::Requests,
            ProductMethod::PhoneStatus => ProductLane::Requests,
            ProductMethod::PairingCreate => ProductLane::Requests,
            ProductMethod::PairingPending => ProductLane::Requests,
            ProductMethod::PairingStatus => ProductLane::Requests,
            ProductMethod::PairingApprove => ProductLane::Requests,
            ProductMethod::PairingDeny => ProductLane::Controls,
            ProductMethod::PairingCancel => ProductLane::Controls,
            ProductMethod::PairingSetLinking => ProductLane::Requests,
            ProductMethod::PairingSetTunnel => ProductLane::Requests,
            ProductMethod::PairingTunnel => ProductLane::Requests,
            ProductMethod::GithubLiveEvents => ProductLane::Requests,
            ProductMethod::GithubStatus => ProductLane::Requests,
            ProductMethod::GithubConnect => ProductLane::Requests,
            ProductMethod::DevicesList => ProductLane::Requests,
            ProductMethod::GithubCancel => ProductLane::Requests,
            ProductMethod::GithubDisconnect => ProductLane::Requests,
            ProductMethod::GithubRepositories => ProductLane::Requests,
            ProductMethod::GithubFeed => ProductLane::Requests,
            ProductMethod::GithubComments => ProductLane::Requests,
            ProductMethod::GithubAddComment => ProductLane::Requests,
            ProductMethod::GithubReactComment => ProductLane::Requests,
            ProductMethod::GithubUnreactComment => ProductLane::Requests,
            ProductMethod::PeerEnroll => ProductLane::Requests,
            ProductMethod::PeerList => ProductLane::Requests,
            ProductMethod::PeerForget => ProductLane::Requests,
            ProductMethod::PeerRelay => ProductLane::Requests,
            ProductMethod::PeerFollow => ProductLane::Requests,
            ProductMethod::RemoteList => ProductLane::Requests,
            ProductMethod::RemoteAdd => ProductLane::Requests,
            ProductMethod::RemoteRemove => ProductLane::Requests,
            ProductMethod::RemoteCredential => ProductLane::Requests,
            ProductMethod::GrantsSubscribe => ProductLane::Requests,
            ProductMethod::GrantsPage => ProductLane::Requests,
            ProductMethod::GrantsUnsubscribe => ProductLane::Requests,
            ProductMethod::ConversationSubscribe => ProductLane::Requests,
            ProductMethod::ConversationSubscribeList => ProductLane::Requests,
            ProductMethod::ConversationUnsubscribe => ProductLane::Requests,
            ProductMethod::ConversationShare => ProductLane::Requests,
            ProductMethod::ConversationUnshare => ProductLane::Requests,
            ProductMethod::ConversationShares => ProductLane::Requests,
            ProductMethod::DirectoryShare => ProductLane::Requests,
            ProductMethod::DirectoryRevoke => ProductLane::Requests,
            ProductMethod::DirectoryGrants => ProductLane::Requests,
            ProductMethod::ConversationPermissionRules => ProductLane::Requests,
            ProductMethod::ConversationRevokePermissionRule => ProductLane::Requests,
            ProductMethod::WorkspacePublish => ProductLane::Requests,
            ProductMethod::WorkspaceAnswer => ProductLane::Requests,
            ProductMethod::WorkspaceRead => ProductLane::Requests,
            ProductMethod::WorkspaceArrange => ProductLane::Requests,
            ProductMethod::WorkspaceClosePane => ProductLane::Requests,
            ProductMethod::ChannelCreate => ProductLane::Requests,
            ProductMethod::OwnerTransfer => ProductLane::Requests,
            ProductMethod::OwnerChoices => ProductLane::Requests,
            ProductMethod::OwnerPeople => ProductLane::Requests,
            ProductMethod::ChannelList => ProductLane::Requests,
            ProductMethod::ChannelSetCoordinator => ProductLane::Requests,
            ProductMethod::ChannelSetDefaults => ProductLane::Requests,
            ProductMethod::ChannelSetHome => ProductLane::Requests,
            ProductMethod::ChannelFolderPack => ProductLane::Requests,
            ProductMethod::ChannelFolderRead => ProductLane::Requests,
            ProductMethod::ChannelIcon => ProductLane::Requests,
            ProductMethod::ChannelFolderSeed => ProductLane::Requests,
            ProductMethod::ReplyStyleRead => ProductLane::Requests,
            ProductMethod::ReplyStyleSet => ProductLane::Requests,
            ProductMethod::ConversationSubscribeEvents => ProductLane::Requests,
            ProductMethod::ConversationReadEarlier => ProductLane::Requests,
            ProductMethod::ConversationWhoami => ProductLane::Requests,
            ProductMethod::ConversationReadTranscript => ProductLane::Requests,
            ProductMethod::ConversationSearchTranscript => ProductLane::Requests,
            ProductMethod::ConversationReadAttachment => ProductLane::ArtifactReads,
            ProductMethod::ConversationPeek => ProductLane::Requests,
            ProductMethod::ConversationSetModel => ProductLane::Requests,
            ProductMethod::ConversationSwitchAgent => ProductLane::Requests,
            ProductMethod::ConversationStartFresh => ProductLane::Requests,
            ProductMethod::ConversationFork => ProductLane::Requests,
            ProductMethod::VaultStatus => ProductLane::Requests,
            ProductMethod::VaultSetup => ProductLane::Requests,
            ProductMethod::VaultUnlock => ProductLane::Requests,
            ProductMethod::VaultChangePassphrase => ProductLane::Requests,
            ProductMethod::VaultMakeRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultConfirmRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultUnlockWithRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultLock => ProductLane::Requests,
            ProductMethod::BoatStatus => ProductLane::Requests,
            ProductMethod::BoatSave => ProductLane::Requests,
            ProductMethod::BoatSignIn => ProductLane::Requests,
            ProductMethod::BoatCancelSignIn => ProductLane::Requests,
            ProductMethod::BoatDisconnect => ProductLane::Requests,
            ProductMethod::Agent37Status => ProductLane::Requests,
            ProductMethod::Agent37Save => ProductLane::Requests,
            ProductMethod::Agent37Disconnect => ProductLane::Requests,
            ProductMethod::CloudRead => ProductLane::Requests,
            ProductMethod::CloudChoose => ProductLane::Requests,
            ProductMethod::PreviewOpen => ProductLane::Requests,
            ProductMethod::CloudAwsProfiles => ProductLane::Requests,
            ProductMethod::CloudAwsBegin => ProductLane::Requests,
            ProductMethod::CloudAwsRead => ProductLane::Requests,
            ProductMethod::CloudAwsPlan => ProductLane::Requests,
            ProductMethod::CloudAwsBack => ProductLane::Requests,
            ProductMethod::CloudAwsApprove => ProductLane::Requests,
            ProductMethod::CloudAwsRemove => ProductLane::Requests,
            ProductMethod::CloudAwsAgain => ProductLane::Requests,
            ProductMethod::CloudAwsClose => ProductLane::Requests,
            ProductMethod::CloudAwsGateway => ProductLane::Requests,
            ProductMethod::CloudBoxesList => ProductLane::Requests,
            ProductMethod::CloudBoxesCreate => ProductLane::Requests,
            ProductMethod::CloudBoxesEnsure => ProductLane::Requests,
            ProductMethod::CloudBoxesWake => ProductLane::Requests,
            ProductMethod::CloudBoxesSleep => ProductLane::Requests,
            ProductMethod::CloudBoxesRename => ProductLane::Requests,
            ProductMethod::CloudBoxesDelete => ProductLane::Requests,
            ProductMethod::ConversationWebhookCursor => ProductLane::Requests,
            ProductMethod::ConversationWebhookReset => ProductLane::Requests,
            ProductMethod::ConversationResetSandbox => ProductLane::Requests,
            ProductMethod::VoiceStatus => ProductLane::Requests,
            ProductMethod::VoiceSaveKey => ProductLane::Requests,
            ProductMethod::VoiceForgetKey => ProductLane::Requests,
            ProductMethod::VoiceStartCall => ProductLane::Requests,
            ProductMethod::VoiceRead => ProductLane::Requests,
            ProductMethod::VoiceRenewCall => ProductLane::Requests,
            ProductMethod::VoiceEndCall => ProductLane::Requests,
            ProductMethod::TerminalOpen => ProductLane::Requests,
            ProductMethod::TerminalList => ProductLane::Requests,
            ProductMethod::TerminalAttach => ProductLane::Requests,
            ProductMethod::TerminalFocus => ProductLane::Requests,
            ProductMethod::TerminalFit => ProductLane::Requests,
            ProductMethod::TerminalDetach => ProductLane::Requests,
            ProductMethod::TerminalInput => ProductLane::Requests,
            ProductMethod::TerminalHistory => ProductLane::Requests,
            ProductMethod::TerminalRead => ProductLane::Requests,
            ProductMethod::TerminalClose => ProductLane::Requests,
            ProductMethod::TerminalRename => ProductLane::Requests,
            ProductMethod::TerminalResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalSetResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalForgetSaved => ProductLane::Requests,
            ProductMethod::IssueCreate => ProductLane::Requests,
            ProductMethod::IssueList => ProductLane::Requests,
            ProductMethod::IssueRead => ProductLane::Requests,
            ProductMethod::IssueSlot => ProductLane::Requests,
            ProductMethod::IssueSlotCall => ProductLane::Requests,
            ProductMethod::IssueSlotClose => ProductLane::Requests,
            ProductMethod::IssueReadText => ProductLane::Requests,
            ProductMethod::IssueUpdate => ProductLane::Requests,
            ProductMethod::IssueSetStatus => ProductLane::Requests,
            ProductMethod::IssueHandOff => ProductLane::Requests,
            ProductMethod::IssueSetHelper => ProductLane::Requests,
            ProductMethod::IssueComment => ProductLane::Requests,
            ProductMethod::IssueLinkExternal => ProductLane::Requests,
            ProductMethod::ChangesRead => ProductLane::ChangeReads,
            ProductMethod::ChangesFile => ProductLane::ChangeReads,
            ProductMethod::ChangesGuideRead => ProductLane::ChangeReads,
            ProductMethod::ChangesGuideSet => ProductLane::ChangeReads,
            ProductMethod::IssueReadSource => ProductLane::Requests,
            ProductMethod::IssueSetSource => ProductLane::Requests,
            ProductMethod::IssueSync => ProductLane::Requests,
            ProductMethod::IssueReadGithub => ProductLane::Requests,
            ProductMethod::IssueFollow => ProductLane::Requests,
            ProductMethod::IssueChildren => ProductLane::Requests,
            ProductMethod::ShareGrant => ProductLane::Requests,
            ProductMethod::ShareRevoke => ProductLane::Requests,
            ProductMethod::ShareList => ProductLane::Requests,
            ProductMethod::ShareReceived => ProductLane::Requests,
            ProductMethod::ShareChats => ProductLane::Requests,
            ProductMethod::ShareCandidates => ProductLane::Requests,
            ProductMethod::OrgKeys => ProductLane::Requests,
            ProductMethod::OrgAttestGateway => ProductLane::Requests,
            ProductMethod::OrgAttestSession => ProductLane::Requests,
            ProductMethod::ShareOffer => ProductLane::Requests,
            ProductMethod::ShareOfferRevoke => ProductLane::Requests,
            ProductMethod::ShareOffers => ProductLane::Requests,
            ProductMethod::OrgLink => ProductLane::Requests,
            ProductMethod::OrgGatewayProof => ProductLane::Requests,
            ProductMethod::OrgUnlink => ProductLane::Requests,
            ProductMethod::EnterpriseStatus => ProductLane::Requests,
            ProductMethod::EnterpriseLeave => ProductLane::Requests,
            ProductMethod::EnterpriseInspectInvite => ProductLane::Requests,
            ProductMethod::EnterpriseJoin => ProductLane::Requests,
            ProductMethod::EnterpriseRepin => ProductLane::Requests,
            ProductMethod::EnterpriseInvites => ProductLane::Requests,
            ProductMethod::EnterprisePrepareAdmin => ProductLane::Requests,
            ProductMethod::EnterpriseInvite => ProductLane::Requests,
            ProductMethod::EnterpriseWithdrawInvite => ProductLane::Requests,
            ProductMethod::EnterpriseRemoveOrg => ProductLane::Requests,
            ProductMethod::EnterpriseSetPolicy => ProductLane::Requests,
            ProductMethod::EnterpriseSetIdentity => ProductLane::Requests,
            ProductMethod::EnterpriseAdminsSet => ProductLane::Requests,
            ProductMethod::EnterprisePersonRename => ProductLane::Requests,
            ProductMethod::EnterprisePersonSuspend => ProductLane::Requests,
            ProductMethod::EnterprisePersonRemove => ProductLane::Requests,
            ProductMethod::EnterprisePersonRestore => ProductLane::Requests,
            ProductMethod::EnterprisePeople => ProductLane::Requests,
            ProductMethod::OrgPolicyGet => ProductLane::Requests,
            ProductMethod::OrgPolicySet => ProductLane::Requests,
            ProductMethod::DirectorySearch => ProductLane::Requests,
            ProductMethod::DirectoryTeams => ProductLane::Requests,
            ProductMethod::OrgLinkStatus => ProductLane::Requests,
            ProductMethod::GuestRefresh => ProductLane::Requests,
            ProductMethod::GuestKey => ProductLane::Requests,
            ProductMethod::GuestDial => ProductLane::Requests,
            ProductMethod::GuestHangUp => ProductLane::Requests,
            ProductMethod::VisitorStatement => ProductLane::Requests,
            ProductMethod::BudgetList => ProductLane::Requests,
            ProductMethod::BudgetSet => ProductLane::Requests,
            ProductMethod::BudgetRemove => ProductLane::Requests,
            ProductMethod::ModelUsageList => ProductLane::Requests,
            ProductMethod::UsageSummary => ProductLane::Requests,
            ProductMethod::ModelAccountGet => ProductLane::Requests,
            ProductMethod::ModelAccountSetKey => ProductLane::Requests,
            ProductMethod::ModelAccountClearKey => ProductLane::Requests,
            ProductMethod::ProfileList => ProductLane::Requests,
            ProductMethod::ProfileSave => ProductLane::Requests,
            ProductMethod::ProfileRemove => ProductLane::Requests,
            ProductMethod::ProfileAttachConnector => ProductLane::Requests,
            ProductMethod::ProfileDetachConnector => ProductLane::Requests,
            ProductMethod::ConnectorList => ProductLane::Requests,
            ProductMethod::ConnectorCreate => ProductLane::Requests,
            ProductMethod::ConnectorRemove => ProductLane::Requests,
            ProductMethod::ConversationSetProfile => ProductLane::Requests,
            ProductMethod::ConnectorAuthorize => ProductLane::Requests,
            ProductMethod::ConnectorRevoke => ProductLane::Requests,
            ProductMethod::GithubAppRead => ProductLane::Requests,
            ProductMethod::GithubAppRegister => ProductLane::Requests,
            ProductMethod::NessaCloudStatus => ProductLane::Requests,
            ProductMethod::NessaCloudSignIn => ProductLane::Requests,
            ProductMethod::NessaCloudCancelSignIn => ProductLane::Requests,
            ProductMethod::NessaCloudDisconnect => ProductLane::Requests,
            ProductMethod::NessaCloudHooksList => ProductLane::Requests,
            ProductMethod::NessaCloudHooksCreate => ProductLane::Requests,
            ProductMethod::NessaCloudHooksSetSigningSecret => ProductLane::Requests,
            ProductMethod::NessaCloudHooksRevoke => ProductLane::Requests,
            ProductMethod::NessaCloudHooksDeadLetters => ProductLane::Requests,
            ProductMethod::NessaCloudHooksDismissDeadLetter => ProductLane::Requests,
            ProductMethod::ArtifactCreate => ProductLane::Controls,
            ProductMethod::ArtifactRename => ProductLane::Controls,
            ProductMethod::ArtifactMove => ProductLane::Controls,
            ProductMethod::ArtifactDelete => ProductLane::Controls,
            ProductMethod::ArtifactChats => ProductLane::Requests,
            ProductMethod::ArtifactLink => ProductLane::Controls,
            ProductMethod::ArtifactUnlink => ProductLane::Controls,
            ProductMethod::ArtifactFollow => ProductLane::Requests,
            ProductMethod::FolderList => ProductLane::Requests,
            ProductMethod::FolderCreate => ProductLane::Controls,
            ProductMethod::FolderRename => ProductLane::Controls,
            ProductMethod::FolderMove => ProductLane::Controls,
            ProductMethod::FolderDelete => ProductLane::Controls,
            ProductMethod::DocJoin => ProductLane::ArtifactReads,
            ProductMethod::DocKeep => ProductLane::ArtifactReads,
            ProductMethod::DocPersonKey => ProductLane::Requests,
            ProductMethod::DocPart => ProductLane::ArtifactReads,
            ProductMethod::DocChange => ProductLane::Requests,
            ProductMethod::DocPresence => ProductLane::Requests,
            ProductMethod::DocDone => ProductLane::Requests,
            ProductMethod::DocLeave => ProductLane::Requests,
            ProductMethod::PageList => ProductLane::Requests,
            ProductMethod::PageFind => ProductLane::Requests,
            ProductMethod::PageRead => ProductLane::Requests,
            ProductMethod::PageReleases => ProductLane::Requests,
            ProductMethod::PageSaves => ProductLane::Requests,
            ProductMethod::PageVisits => ProductLane::Requests,
            ProductMethod::PagePublish => ProductLane::Requests,
            ProductMethod::PageRestore => ProductLane::Requests,
            ProductMethod::PageRestoreSave => ProductLane::Requests,
            ProductMethod::PageSetAccess => ProductLane::Requests,
            ProductMethod::PageReplaceLink => ProductLane::Requests,
            ProductMethod::PageSetOptions => ProductLane::Requests,
            ProductMethod::PageSetLive => ProductLane::Requests,
            ProductMethod::PageSetServerUnlock => ProductLane::Requests,
            ProductMethod::PageTakeDown => ProductLane::Requests,
            ProductMethod::PageDelete => ProductLane::Requests,
            ProductMethod::PageInvite => ProductLane::Requests,
            ProductMethod::PageSetRole => ProductLane::Requests,
            ProductMethod::PageRemovePerson => ProductLane::Requests,
            ProductMethod::PagePublishDraft => ProductLane::Requests,
            ProductMethod::PageCloseDraft => ProductLane::Requests,
            ProductMethod::PagePeople => ProductLane::Requests,
            ProductMethod::PageCopy => ProductLane::Requests,
            ProductMethod::PageCheckOut => ProductLane::Requests,
            ProductMethod::PageStanding => ProductLane::Requests,
            ProductMethod::CopiesStatus => ProductLane::Requests,
            ProductMethod::CopiesSet => ProductLane::Requests,
            ProductMethod::CopiesSetArtifact => ProductLane::Requests,
            ProductMethod::CopiesComputers => ProductLane::Requests,
            ProductMethod::CopiesList => ProductLane::Requests,
            ProductMethod::CopiesFind => ProductLane::Requests,
            ProductMethod::CopiesRead => ProductLane::ArtifactReads,
            ProductMethod::AccountKeyStatus => ProductLane::Requests,
            ProductMethod::AccountKeyCreate => ProductLane::Requests,
            ProductMethod::AccountKeyRequestApproval => ProductLane::Requests,
            ProductMethod::AccountKeyConfirmRequest => ProductLane::Requests,
            ProductMethod::AccountKeyCancelRequest => ProductLane::Requests,
            ProductMethod::AccountKeyApprovals => ProductLane::Requests,
            ProductMethod::AccountKeyApprove => ProductLane::Requests,
            ProductMethod::AccountKeyDeny => ProductLane::Requests,
            ProductMethod::AccountKeyRecover => ProductLane::Requests,
            ProductMethod::AccountKeyDevices => ProductLane::Requests,
            ProductMethod::AccountKeyRemoveDevice => ProductLane::Requests,
            ProductMethod::AccountKeyReplaceCode => ProductLane::Requests,
            ProductMethod::AccountKeyAcceptReplaced => ProductLane::Requests,
            ProductMethod::AccountKeySetServerAccess => ProductLane::Requests,
            ProductMethod::AccountKeyUnlocks => ProductLane::Requests,
            ProductMethod::NessaCloudUsage => ProductLane::Requests,
            ProductMethod::ComputeAccounts => ProductLane::Requests,
            ProductMethod::ComputeConnect => ProductLane::Requests,
            ProductMethod::ComputeDisconnect => ProductLane::Requests,
            ProductMethod::ComputePrices => ProductLane::Requests,
            ProductMethod::ComputeOffers => ProductLane::Requests,
            ProductMethod::ComputeGroups => ProductLane::Requests,
            ProductMethod::ComputeGroup => ProductLane::Requests,
            ProductMethod::ComputeStart => ProductLane::Requests,
            ProductMethod::ComputeStop => ProductLane::Controls,
            ProductMethod::ComputeAddresses => ProductLane::Requests,
            ProductMethod::ComputeRun => ProductLane::Requests,
            ProductMethod::ComputeStartJob => ProductLane::Requests,
            ProductMethod::ComputeReadJob => ProductLane::Requests,
            ProductMethod::ComputeStopJob => ProductLane::Controls,
        }
    }

    pub const fn answered_within(self) -> TimeLimit {
        match self {
            ProductMethod::CredentialIssue => TimeLimit::Always(Duration::from_millis(40000)),
            ProductMethod::ConversationCreate => {
                TimeLimit::With(&["channelId", "environment"], Duration::from_millis(363000))
            }
            ProductMethod::ConversationRecordsHead => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationRecordsPage => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationSend => TimeLimit::Always(Duration::from_millis(363000)),
            ProductMethod::ConversationSteer => TimeLimit::Always(Duration::from_millis(363000)),
            ProductMethod::ConversationDelete => TimeLimit::Always(Duration::from_millis(243000)),
            ProductMethod::ConversationCatalogueHead => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationCatalogueManifest => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationCatalogueResolve => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::McpCallTool => TimeLimit::Always(Duration::from_millis(370000)),
            ProductMethod::McpReadResource => TimeLimit::Always(Duration::from_millis(370000)),
            ProductMethod::McpSendMessage => TimeLimit::Always(Duration::from_millis(370000)),
            ProductMethod::McpUpdateModelContext => {
                TimeLimit::Always(Duration::from_millis(370000))
            }
            ProductMethod::McpServersSave => TimeLimit::Always(Duration::from_millis(70000)),
            ProductMethod::McpServersRemove => TimeLimit::Always(Duration::from_millis(70000)),
            ProductMethod::McpServersInspect => TimeLimit::Always(Duration::from_millis(40000)),
            ProductMethod::McpServersAuthorize => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::McpServersRevoke => TimeLimit::Always(Duration::from_millis(70000)),
            ProductMethod::GithubLiveEvents => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::GithubStatus => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::GithubConnect => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::GithubCancel => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::GithubDisconnect => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::GithubRepositories => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::GithubFeed => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::GithubComments => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::GithubAddComment => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::GithubReactComment => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::GithubUnreactComment => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::ConversationSubscribe => TimeLimit::Always(Duration::from_millis(40000)),
            ProductMethod::ConversationSubscribeList => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationSubscribeEvents => {
                TimeLimit::Always(Duration::from_millis(40000))
            }
            ProductMethod::ConversationPeek => TimeLimit::Always(Duration::from_millis(40000)),
            ProductMethod::CloudBoxesCreate => TimeLimit::Always(Duration::from_millis(240000)),
            ProductMethod::CloudBoxesEnsure => TimeLimit::Always(Duration::from_millis(240000)),
            ProductMethod::CloudBoxesWake => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::CloudBoxesSleep => TimeLimit::Always(Duration::from_millis(60000)),
            ProductMethod::CloudBoxesDelete => TimeLimit::Always(Duration::from_millis(60000)),
            ProductMethod::ConversationWebhookCursor => {
                TimeLimit::With(&["includeSourceHead"], Duration::from_millis(40000))
            }
            ProductMethod::EnterpriseJoin => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::EnterpriseRepin => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::PagePublish => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::PageSetAccess => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::PagePublishDraft => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::PageCopy => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::PageCheckOut => TimeLimit::Always(Duration::from_millis(120000)),
            ProductMethod::ComputeAccounts => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeConnect => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeDisconnect => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeOffers => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeGroups => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeGroup => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeStart => TimeLimit::Always(Duration::from_millis(2700000)),
            ProductMethod::ComputeStop => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeAddresses => TimeLimit::Always(Duration::from_millis(2700000)),
            ProductMethod::ComputeRun => TimeLimit::Plus("seconds", Duration::from_millis(150000)),
            ProductMethod::ComputeStartJob => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeReadJob => TimeLimit::Always(Duration::from_millis(150000)),
            ProductMethod::ComputeStopJob => TimeLimit::Always(Duration::from_millis(150000)),
            _ => TimeLimit::Ordinary,
        }
    }

    /// The schema definitions a successful answer is one of, as the manifest
    /// declares them; `None` when no definition describes the answer.
    pub const fn result_schemas(self) -> Option<&'static [&'static str]> {
        match self {
            ProductMethod::SessionAuthenticate => Some(&["ProductSessionReady"]),
            ProductMethod::AuthSession => Some(&["ProductSessionReady"]),
            ProductMethod::SessionRefresh => Some(&["ProductSessionReady"]),
            ProductMethod::ServerHealth => None,
            ProductMethod::ServerReach => Some(&["ServerReachResult"]),
            ProductMethod::ProvidersCloseIssue => Some(&["ProviderCloseResult"]),
            ProductMethod::ProvidersProbe => Some(&["ProviderProbeResult"]),
            ProductMethod::ServerActivity => Some(&["ServerActivityResult"]),
            ProductMethod::ServerDrain => Some(&["ServerDrainResult"]),
            ProductMethod::ServerReopen => Some(&["EmptyResult"]),
            ProductMethod::CredentialIssue => {
                Some(&["IssuedCredentialResult", "ExistingCredentialResult"])
            }
            ProductMethod::CredentialIssueWindow => Some(&["IssuedCredentialResult"]),
            ProductMethod::CredentialList => Some(&["CredentialListResult"]),
            ProductMethod::CredentialRevoke => Some(&["CredentialRevokeResult"]),
            ProductMethod::GroupList => Some(&["GroupListResult"]),
            ProductMethod::GroupMembers => Some(&["GroupMembersResult"]),
            ProductMethod::GroupCreate => Some(&["GroupChangeResult"]),
            ProductMethod::PersonRename => Some(&["PersonRenameResult"]),
            ProductMethod::PersonMembership => Some(&["PersonMembershipResult"]),
            ProductMethod::PersonInvite => Some(&["PersonInviteResult"]),
            ProductMethod::PersonInvites => Some(&["PersonInvitesResult"]),
            ProductMethod::PersonWithdrawInvite => Some(&["PersonChangeResult"]),
            ProductMethod::PersonRemove => Some(&["PersonChangeResult"]),
            ProductMethod::PersonRestore => Some(&["PersonChangeResult"]),
            ProductMethod::PersonSetRole => Some(&["PersonChangeResult"]),
            ProductMethod::GroupRename => Some(&["GroupChangeResult"]),
            ProductMethod::GroupMove => Some(&["GroupChangeResult"]),
            ProductMethod::GroupDelete => Some(&["GroupChangeResult"]),
            ProductMethod::GroupAddMember => Some(&["GroupChangeResult"]),
            ProductMethod::GroupRemoveMember => Some(&["GroupChangeResult"]),
            ProductMethod::BrowserLoginCode => Some(&["BrowserLoginCodeResult"]),
            ProductMethod::ConversationCreate => Some(&["ConversationCreateResult"]),
            ProductMethod::ConversationRead => Some(&["ConversationView"]),
            ProductMethod::ConversationRecordsHead => Some(&["ConversationRecordsHeadResult"]),
            ProductMethod::ConversationRecordsPage => Some(&["ConversationRecordsPageResult"]),
            ProductMethod::ConversationList => Some(&["ConversationListResult"]),
            ProductMethod::ConversationObserve => Some(&["ConversationObserveResult"]),
            ProductMethod::ConversationSend => Some(&["ConversationReceipt"]),
            ProductMethod::ConversationSteer => Some(&["ConversationReceipt"]),
            ProductMethod::ConversationRemove => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationStop => Some(&["ConversationCommandReceipt"]),
            ProductMethod::ConversationReceipt => Some(&["ConversationReceiptResult"]),
            ProductMethod::ConversationMessage => Some(&["ConversationMessageReceipt"]),
            ProductMethod::ConversationMessageStatus => Some(&["ConversationMessageStatusResult"]),
            ProductMethod::ConversationAnswer => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationPermissionReview => {
                Some(&["ConversationPermissionReviewResult"])
            }
            ProductMethod::ConversationQuestionReview => {
                Some(&["ConversationQuestionReviewResult"])
            }
            ProductMethod::ConversationAnswerQuestion => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationCancel => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationClose => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationArchive => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationUnarchive => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationRename => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationDecisions => Some(&["ConversationDecisionsResult"]),
            ProductMethod::ConversationPauseAutoPick => Some(&["ConversationPauseAutoPickResult"]),
            ProductMethod::DecisionExplain => Some(&["DecisionExplainResult"]),
            ProductMethod::DecisionLog => Some(&["DecisionLogResult"]),
            ProductMethod::DecisionOverview => Some(&["DecisionOverviewResult"]),
            ProductMethod::DecisionHelperSettings => Some(&["DecisionHelperSettingsState"]),
            ProductMethod::DecisionSetHelper => Some(&["DecisionSetHelperResult"]),
            ProductMethod::DecisionHelperQueue => Some(&["DecisionHelperQueueResult"]),
            ProductMethod::DecisionShowAnyway => Some(&["DecisionShowAnywayResult"]),
            ProductMethod::DecisionForgetNote => Some(&["DecisionForgetNoteResult"]),
            ProductMethod::ProjectRules => Some(&["ProjectRulesResult"]),
            ProductMethod::RuleChange => Some(&["RuleChangeResult"]),
            ProductMethod::ConversationDelete => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationReorder => Some(&["ConversationReorderResult"]),
            ProductMethod::ArtifactRead => Some(&["ArtifactReadResult"]),
            ProductMethod::ArtifactGet => Some(&["ArtifactGetResult"]),
            ProductMethod::ArtifactVersions => Some(&["ArtifactVersionsResult"]),
            ProductMethod::ArtifactLibrary => Some(&["ArtifactLibraryResult"]),
            ProductMethod::ArtifactOpened => Some(&["ArtifactOpenedResult"]),
            ProductMethod::ArtifactRevise => Some(&["ArtifactWriteResult"]),
            ProductMethod::ArtifactSave => Some(&["ArtifactSaveResult"]),
            ProductMethod::TabOpen => Some(&["TabOpenResult"]),
            ProductMethod::RecordList => Some(&["AppRecordListResult"]),
            ProductMethod::RecordRead => Some(&["AppRecordReadResult"]),
            ProductMethod::RecordWrite => Some(&["AppRecordWriteResult"]),
            ProductMethod::RecordDelete => Some(&["AppRecordDeleteResult"]),
            ProductMethod::ReferenceOpen => Some(&["ReferenceOpenResult"]),
            ProductMethod::ArtifactComments => Some(&["ArtifactCommentsResult"]),
            ProductMethod::ArtifactReplies => Some(&["ArtifactRepliesResult"]),
            ProductMethod::ArtifactComment => Some(&["ArtifactCommentResult"]),
            ProductMethod::ArtifactReply => Some(&["ArtifactCommentResult"]),
            ProductMethod::ArtifactResolve => Some(&["ArtifactCommentResult"]),
            ProductMethod::AttachmentBegin => Some(&["AttachmentBeginResult"]),
            ProductMethod::AttachmentWrite => Some(&["AttachmentWriteResult"]),
            ProductMethod::AgentAccountList => Some(&["AgentAccountListResult"]),
            ProductMethod::AgentAccountAdd => Some(&["AgentAccount"]),
            ProductMethod::AgentAccountRename => Some(&["AgentAccount"]),
            ProductMethod::AgentAccountSetDefault => Some(&["EmptyResult"]),
            ProductMethod::AgentAccountSetKey => Some(&["AgentAccount"]),
            ProductMethod::AgentAccountRemove => Some(&["AgentAccount"]),
            ProductMethod::AgentAccountSignInCommand => Some(&["AgentAccountSignInCommandResult"]),
            ProductMethod::AgentsList => Some(&["AgentsListResult"]),
            ProductMethod::AgentsDescribe => Some(&["AgentsDescribeResult"]),
            ProductMethod::AgentsApplyLaunchSources => Some(&["AgentsApplyLaunchSourcesResult"]),
            ProductMethod::AgentsSetLaunchSource => Some(&["AgentsSetLaunchSourceResult"]),
            ProductMethod::AgentsSetNativeHooks => Some(&["AgentsSetNativeHooksResult"]),
            ProductMethod::AgentsFollow => Some(&["EmptyResult"]),
            ProductMethod::FollowsStop => Some(&["EmptyResult"]),
            ProductMethod::AgentsRuntimeStatus => Some(&["AgentsRuntimeStatusResult"]),
            ProductMethod::AgentsRecheckRuntimes => Some(&["AgentsRecheckRuntimesResult"]),
            ProductMethod::AgentsSetExecutablePath => Some(&["AgentsSetExecutablePathResult"]),
            ProductMethod::AgentsSetEnabled => Some(&["AgentsSetEnabledResult"]),
            ProductMethod::ConversationSetApprovalMode => {
                Some(&["ConversationSetApprovalModeResult"])
            }
            ProductMethod::ConversationSetUsageLimitAutoContinue => {
                Some(&["ConversationSetUsageLimitAutoContinueResult"])
            }
            ProductMethod::ConversationCatalogueHead => Some(&["ConversationCatalogueHeadResult"]),
            ProductMethod::ConversationCatalogueManifest => {
                Some(&["ConversationCatalogueManifestResult"])
            }
            ProductMethod::ConversationCatalogueResolve => {
                Some(&["ConversationCatalogueResolveResult"])
            }
            ProductMethod::McpCallTool => Some(&["McpCallToolResult"]),
            ProductMethod::McpReadResource => Some(&["McpReadResourceResult"]),
            ProductMethod::McpReleaseApp => Some(&["ConversationMutationResult"]),
            ProductMethod::McpSendMessage => Some(&["McpSendMessageResult"]),
            ProductMethod::McpUpdateModelContext => Some(&["ConversationMutationResult"]),
            ProductMethod::McpServersList => Some(&["McpServersListResult"]),
            ProductMethod::McpServersSave => Some(&["McpServersWriteResult"]),
            ProductMethod::McpServersRemove => Some(&["McpServersWriteResult"]),
            ProductMethod::McpServersInspect => Some(&["McpServersInspectResult"]),
            ProductMethod::McpServersAuthorize => Some(&["McpServersAuthorizeResult"]),
            ProductMethod::McpServersRevoke => Some(&["McpServersRevokeResult"]),
            ProductMethod::AppsTrusted => Some(&["AppsTrustedResult"]),
            ProductMethod::AppsUntrust => Some(&["AppsUntrustResult"]),
            ProductMethod::AppsStarter => Some(&["AppsPackageResult"]),
            ProductMethod::AppsReview => Some(&["AppReview"]),
            ProductMethod::AppsInstall => Some(&["AppsInstallResult"]),
            ProductMethod::AppsUpdate => Some(&["AppsUpdateResult"]),
            ProductMethod::AppsInstalled => Some(&["AppsInstalledResult"]),
            ProductMethod::AppsRead => Some(&["AppsPackageResult"]),
            ProductMethod::AppsCatalogue => Some(&["AppsCatalogueResult"]),
            ProductMethod::AppsCatalogueRead => Some(&["AppsPackageResult"]),
            ProductMethod::AppsUninstall => Some(&["AppsUninstallResult"]),
            ProductMethod::AppsApproveVersion => Some(&["AppsApproveVersionResult"]),
            ProductMethod::AppsBlockSource => Some(&["AppsBlockSourceResult"]),
            ProductMethod::AppsSetMounted => Some(&["AppsSetMountedResult"]),
            ProductMethod::AppsPermissions => Some(&["AppsPermissionsResult"]),
            ProductMethod::AppsSetPermission => Some(&["AppsSetPermissionResult"]),
            ProductMethod::AppsIssueCredential => Some(&["AppsIssueCredentialResult"]),
            ProductMethod::AppsRevokeCredentials => Some(&["AppsRevokeCredentialsResult"]),
            ProductMethod::AppsStop => Some(&["AppsStopResult"]),
            ProductMethod::AppsTransferBegin => Some(&["AppsTransferBeginResult"]),
            ProductMethod::AppsTransferWrite => Some(&["AppsTransferWriteResult"]),
            ProductMethod::AppsTransferRead => Some(&["AppsTransferReadResult"]),
            ProductMethod::PhoneEndpoint => Some(&["PhoneDiscovery"]),
            ProductMethod::PhoneAuthorize => Some(&["PhoneAuthorizationStatus"]),
            ProductMethod::PhoneStatus => Some(&["PhoneAuthorizationStatus"]),
            ProductMethod::PairingCreate => Some(&["PairingCreateResult"]),
            ProductMethod::PairingPending => Some(&["PairingPendingResult"]),
            ProductMethod::PairingStatus => Some(&["PairingOwnerStatus"]),
            ProductMethod::PairingApprove => Some(&["PairingApproveResult"]),
            ProductMethod::PairingDeny => Some(&["PairingOwnerStatus"]),
            ProductMethod::PairingCancel => Some(&["PairingOwnerStatus"]),
            ProductMethod::PairingSetLinking => Some(&["PairingSetLinkingResult"]),
            ProductMethod::PairingSetTunnel => Some(&["PairingSetTunnelResult"]),
            ProductMethod::PairingTunnel => Some(&["PairingTunnelResult"]),
            ProductMethod::GithubLiveEvents => Some(&["GithubConnection"]),
            ProductMethod::GithubStatus => Some(&["GithubConnection"]),
            ProductMethod::GithubConnect => Some(&["GithubConnection"]),
            ProductMethod::DevicesList => Some(&["DevicesListResult"]),
            ProductMethod::GithubCancel => Some(&["GithubConnection"]),
            ProductMethod::GithubDisconnect => Some(&["GithubConnection"]),
            ProductMethod::GithubRepositories => Some(&["GithubRepositoriesResult"]),
            ProductMethod::GithubFeed => Some(&["GithubFeedResult"]),
            ProductMethod::GithubComments => Some(&["GithubCommentsResult"]),
            ProductMethod::GithubAddComment => Some(&["GithubAddCommentResult"]),
            ProductMethod::GithubReactComment => Some(&["GithubReactCommentResult"]),
            ProductMethod::GithubUnreactComment => Some(&["GithubUnreactCommentResult"]),
            ProductMethod::PeerEnroll => Some(&["PeerGateway"]),
            ProductMethod::PeerList => Some(&["PeerListResult"]),
            ProductMethod::PeerForget => Some(&["PeerGateway"]),
            ProductMethod::PeerRelay => Some(&["PeerGateway"]),
            ProductMethod::PeerFollow => Some(&["PeerFollowResult"]),
            ProductMethod::RemoteList => Some(&["RemoteListResult"]),
            ProductMethod::RemoteAdd => Some(&["RemoteGateway"]),
            ProductMethod::RemoteRemove => Some(&["RemoteGateway"]),
            ProductMethod::RemoteCredential => Some(&["RemoteCredentialResult"]),
            ProductMethod::GrantsSubscribe => Some(&["GrantsSubscribeResult"]),
            ProductMethod::GrantsPage => None,
            ProductMethod::GrantsUnsubscribe => Some(&["ConversationSubscribeResult"]),
            ProductMethod::ConversationSubscribe => Some(&["ConversationSubscribeResult"]),
            ProductMethod::ConversationSubscribeList => Some(&["ConversationSubscribeResult"]),
            ProductMethod::ConversationUnsubscribe => Some(&["ConversationSubscribeResult"]),
            ProductMethod::ConversationShare => Some(&["ConversationShareResult"]),
            ProductMethod::ConversationUnshare => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationShares => Some(&["ConversationSharesResult"]),
            ProductMethod::DirectoryShare => Some(&["DirectoryShareResult"]),
            ProductMethod::DirectoryRevoke => Some(&["DirectoryRevokeResult"]),
            ProductMethod::DirectoryGrants => Some(&["DirectoryGrantsResult"]),
            ProductMethod::ConversationPermissionRules => {
                Some(&["ConversationPermissionRulesResult"])
            }
            ProductMethod::ConversationRevokePermissionRule => {
                Some(&["ConversationRevokePermissionRuleResult"])
            }
            ProductMethod::WorkspacePublish => Some(&["WorkspacePublishResult"]),
            ProductMethod::WorkspaceAnswer => Some(&["WorkspaceAnswerResult"]),
            ProductMethod::WorkspaceRead => Some(&["WorkspaceReadResult"]),
            ProductMethod::WorkspaceArrange => Some(&["WorkspaceControlResult"]),
            ProductMethod::WorkspaceClosePane => Some(&["WorkspaceControlResult"]),
            ProductMethod::ChannelCreate => Some(&["ChannelCreateResult"]),
            ProductMethod::OwnerTransfer => Some(&["OwnerTransferResult"]),
            ProductMethod::OwnerChoices => Some(&["OwnerChoicesResult"]),
            ProductMethod::OwnerPeople => Some(&["OwnerPeopleResult"]),
            ProductMethod::ChannelList => Some(&["ChannelListResult"]),
            ProductMethod::ChannelSetCoordinator => Some(&["ChannelSetCoordinatorResult"]),
            ProductMethod::ChannelSetDefaults => Some(&["ChannelSetDefaultsResult"]),
            ProductMethod::ChannelSetHome => Some(&["ChannelSetHomeResult"]),
            ProductMethod::ChannelFolderPack => Some(&["ChannelFolderPackResult"]),
            ProductMethod::ChannelFolderRead => Some(&["ChannelFolderReadResult"]),
            ProductMethod::ChannelIcon => Some(&["ChannelIconResult"]),
            ProductMethod::ChannelFolderSeed => Some(&["ChannelFolderSeedResult"]),
            ProductMethod::ReplyStyleRead => Some(&["ReplyStyles"]),
            ProductMethod::ReplyStyleSet => Some(&["ReplyStyles"]),
            ProductMethod::ConversationSubscribeEvents => Some(&["ConversationSubscribeResult"]),
            ProductMethod::ConversationReadEarlier => Some(&["ConversationEarlier"]),
            ProductMethod::ConversationWhoami => Some(&["SessionIdentity"]),
            ProductMethod::ConversationReadTranscript => Some(&["TranscriptPage"]),
            ProductMethod::ConversationSearchTranscript => Some(&["TranscriptPage"]),
            ProductMethod::ConversationReadAttachment => Some(&["TranscriptAttachmentRange"]),
            ProductMethod::ConversationPeek => Some(&["ConversationPeekResult"]),
            ProductMethod::ConversationSetModel => Some(&["ConversationSetModelResult"]),
            ProductMethod::ConversationSwitchAgent => Some(&["ConversationSwitchAgentResult"]),
            ProductMethod::ConversationStartFresh => Some(&["ConversationMutationResult"]),
            ProductMethod::ConversationFork => Some(&["ConversationCreateResult"]),
            ProductMethod::VaultStatus => Some(&["VaultStatus"]),
            ProductMethod::VaultSetup => Some(&["VaultStatus"]),
            ProductMethod::VaultUnlock => Some(&["VaultStatus"]),
            ProductMethod::VaultChangePassphrase => Some(&["VaultPassphraseChangeStatus"]),
            ProductMethod::VaultMakeRecoveryCode => Some(&["VaultRecoveryCode"]),
            ProductMethod::VaultConfirmRecoveryCode => Some(&["VaultStatus"]),
            ProductMethod::VaultUnlockWithRecoveryCode => Some(&["VaultStatus"]),
            ProductMethod::VaultLock => Some(&["VaultStatus"]),
            ProductMethod::BoatStatus => Some(&["BoatStatus"]),
            ProductMethod::BoatSave => Some(&["BoatStatus"]),
            ProductMethod::BoatSignIn => Some(&["BoatStatus"]),
            ProductMethod::BoatCancelSignIn => Some(&["BoatStatus"]),
            ProductMethod::BoatDisconnect => Some(&["BoatStatus"]),
            ProductMethod::Agent37Status => Some(&["Agent37Status"]),
            ProductMethod::Agent37Save => Some(&["Agent37Status"]),
            ProductMethod::Agent37Disconnect => Some(&["Agent37Status"]),
            ProductMethod::CloudRead => Some(&["CloudChoice"]),
            ProductMethod::CloudChoose => Some(&["CloudChoice"]),
            ProductMethod::PreviewOpen => None,
            ProductMethod::CloudAwsProfiles => Some(&["AwsProfilesResult"]),
            ProductMethod::CloudAwsBegin => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsRead => Some(&["AwsSetupReadResult"]),
            ProductMethod::CloudAwsPlan => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsBack => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsApprove => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsRemove => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsAgain => Some(&["AwsSetupResult"]),
            ProductMethod::CloudAwsClose => None,
            ProductMethod::CloudAwsGateway => Some(&["AwsSetupGatewayResult"]),
            ProductMethod::CloudBoxesList => Some(&["CloudBoxesListResult"]),
            ProductMethod::CloudBoxesCreate => Some(&["CloudBoxCreateResult"]),
            ProductMethod::CloudBoxesEnsure => Some(&["CloudBoxCreateResult"]),
            ProductMethod::CloudBoxesWake => Some(&["CloudBoxWakeResult"]),
            ProductMethod::CloudBoxesSleep => Some(&["CloudBoxResult"]),
            ProductMethod::CloudBoxesRename => Some(&["CloudBoxResult"]),
            ProductMethod::CloudBoxesDelete => Some(&["CloudBoxDeleteResult"]),
            ProductMethod::ConversationWebhookCursor => Some(&["ConversationWebhookCursorResult"]),
            ProductMethod::ConversationWebhookReset => Some(&["ConversationWebhookResetResult"]),
            ProductMethod::ConversationResetSandbox => Some(&["ConversationResetSandboxResult"]),
            ProductMethod::VoiceStatus => Some(&["VoiceStatus"]),
            ProductMethod::VoiceSaveKey => Some(&["VoiceStatus"]),
            ProductMethod::VoiceForgetKey => Some(&["VoiceStatus"]),
            ProductMethod::VoiceStartCall => Some(&["VoiceCall"]),
            ProductMethod::VoiceRead => Some(&["VoiceReadResult"]),
            ProductMethod::VoiceRenewCall => Some(&["VoiceCallLeaseResult"]),
            ProductMethod::VoiceEndCall => Some(&["EmptyResult"]),
            ProductMethod::TerminalOpen => Some(&["TerminalOpenResult"]),
            ProductMethod::TerminalList => Some(&["TerminalListResult"]),
            ProductMethod::TerminalAttach => Some(&["EmptyResult"]),
            ProductMethod::TerminalFocus => Some(&["EmptyResult"]),
            ProductMethod::TerminalFit => Some(&["EmptyResult"]),
            ProductMethod::TerminalDetach => Some(&["EmptyResult"]),
            ProductMethod::TerminalInput => Some(&["EmptyResult"]),
            ProductMethod::TerminalHistory => Some(&["EmptyResult"]),
            ProductMethod::TerminalRead => Some(&["TerminalReadResult"]),
            ProductMethod::TerminalClose => Some(&["EmptyResult"]),
            ProductMethod::TerminalRename => Some(&["EmptyResult"]),
            ProductMethod::TerminalResumeSettings => Some(&["TerminalResumeState"]),
            ProductMethod::TerminalSetResumeSettings => Some(&["TerminalResumeState"]),
            ProductMethod::TerminalForgetSaved => Some(&["TerminalResumeState"]),
            ProductMethod::IssueCreate => Some(&["IssueCreateResult"]),
            ProductMethod::IssueList => Some(&["IssueListResult"]),
            ProductMethod::IssueRead => Some(&["IssueReadResult"]),
            ProductMethod::IssueSlot => Some(&["IssueSlotResult"]),
            ProductMethod::IssueSlotCall => Some(&["IssueSlotCallResult"]),
            ProductMethod::IssueSlotClose => Some(&["EmptyResult"]),
            ProductMethod::IssueReadText => Some(&["IssueReadTextResult"]),
            ProductMethod::IssueUpdate => Some(&["IssueUpdateResult"]),
            ProductMethod::IssueSetStatus => Some(&["IssueSetStatusResult"]),
            ProductMethod::IssueHandOff => Some(&["IssueHandOffResult"]),
            ProductMethod::IssueSetHelper => Some(&["IssueSetHelperResult"]),
            ProductMethod::IssueComment => Some(&["IssueCommentResult"]),
            ProductMethod::IssueLinkExternal => Some(&["IssueLinkExternalResult"]),
            ProductMethod::ChangesRead => Some(&["ChangesReadResult"]),
            ProductMethod::ChangesFile => Some(&["ChangesFileResult"]),
            ProductMethod::ChangesGuideRead => Some(&["ChangesGuideReadResult"]),
            ProductMethod::ChangesGuideSet => Some(&["ChangesGuideSetResult"]),
            ProductMethod::IssueReadSource => Some(&["IssueSourceResult"]),
            ProductMethod::IssueSetSource => Some(&["IssueSourceResult"]),
            ProductMethod::IssueSync => Some(&["IssueSyncResult"]),
            ProductMethod::IssueReadGithub => Some(&["IssueReadGithubResult"]),
            ProductMethod::IssueFollow => Some(&["EmptyResult"]),
            ProductMethod::IssueChildren => Some(&["IssueChildrenResult"]),
            ProductMethod::ShareGrant => Some(&["ShareChangeResult"]),
            ProductMethod::ShareRevoke => Some(&["ShareChangeResult"]),
            ProductMethod::ShareList => Some(&["ShareListResult"]),
            ProductMethod::ShareReceived => Some(&["ShareReceivedResult"]),
            ProductMethod::ShareChats => Some(&["ShareChatsResult"]),
            ProductMethod::ShareCandidates => Some(&["ShareCandidatesResult"]),
            ProductMethod::OrgKeys => Some(&["OrgKeysResult"]),
            ProductMethod::OrgAttestGateway => Some(&["OrgStatementResult"]),
            ProductMethod::OrgAttestSession => Some(&["OrgStatementResult"]),
            ProductMethod::ShareOffer => Some(&["ShareOfferResult"]),
            ProductMethod::ShareOfferRevoke => Some(&["EmptyResult"]),
            ProductMethod::ShareOffers => Some(&["ShareOffersResult"]),
            ProductMethod::OrgLink => Some(&["OrgLinkStatusResult"]),
            ProductMethod::OrgGatewayProof => Some(&["OrgGatewayProofResult"]),
            ProductMethod::OrgUnlink => Some(&["OrgUnlinkResult"]),
            ProductMethod::EnterpriseStatus => Some(&["EnterpriseStatusResult"]),
            ProductMethod::EnterpriseLeave => Some(&["EnterpriseLeaveResult"]),
            ProductMethod::EnterpriseInspectInvite => Some(&["EnterpriseInspectInviteResult"]),
            ProductMethod::EnterpriseJoin => Some(&["EnterpriseJoinResult"]),
            ProductMethod::EnterpriseRepin => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterpriseInvites => Some(&["EnterpriseInvitesResult"]),
            ProductMethod::EnterprisePrepareAdmin => Some(&["EnterprisePrepareAdminResult"]),
            ProductMethod::EnterpriseInvite => Some(&["EnterpriseInviteResult"]),
            ProductMethod::EnterpriseWithdrawInvite => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterpriseRemoveOrg => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterpriseSetPolicy => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterpriseSetIdentity => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterpriseAdminsSet => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterprisePersonRename => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterprisePersonSuspend => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterprisePersonRemove => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterprisePersonRestore => Some(&["EnterpriseRevisionResult"]),
            ProductMethod::EnterprisePeople => Some(&["EnterprisePeopleResult"]),
            ProductMethod::OrgPolicyGet => Some(&["OrgPolicyGetResult"]),
            ProductMethod::OrgPolicySet => Some(&["OrgPolicySetResult"]),
            ProductMethod::DirectorySearch => Some(&["DirectorySearchResult"]),
            ProductMethod::DirectoryTeams => Some(&["DirectoryTeamsResult"]),
            ProductMethod::OrgLinkStatus => Some(&["OrgLinkStatusResult"]),
            ProductMethod::GuestRefresh => Some(&["GuestRefreshResult"]),
            ProductMethod::GuestKey => Some(&["GuestKeyResult"]),
            ProductMethod::GuestDial => Some(&["GuestDialResult"]),
            ProductMethod::GuestHangUp => Some(&["EmptyResult"]),
            ProductMethod::VisitorStatement => Some(&["VisitorStatementResult"]),
            ProductMethod::BudgetList => Some(&["BudgetListResult"]),
            ProductMethod::BudgetSet => Some(&["BudgetChangeResult"]),
            ProductMethod::BudgetRemove => Some(&["BudgetChangeResult"]),
            ProductMethod::ModelUsageList => Some(&["ModelUsageListResult"]),
            ProductMethod::UsageSummary => Some(&["UsageSummaryResult"]),
            ProductMethod::ModelAccountGet => Some(&["ModelAccountView"]),
            ProductMethod::ModelAccountSetKey => Some(&["ModelAccountChangeResult"]),
            ProductMethod::ModelAccountClearKey => Some(&["ModelAccountChangeResult"]),
            ProductMethod::ProfileList => Some(&["ProfileListResult"]),
            ProductMethod::ProfileSave => Some(&["ProfileChangeResult"]),
            ProductMethod::ProfileRemove => Some(&["ProfileChangeResult"]),
            ProductMethod::ProfileAttachConnector => Some(&["ProfileChangeResult"]),
            ProductMethod::ProfileDetachConnector => Some(&["ProfileChangeResult"]),
            ProductMethod::ConnectorList => Some(&["ConnectorListResult"]),
            ProductMethod::ConnectorCreate => Some(&["ConnectorChangeResult"]),
            ProductMethod::ConnectorRemove => Some(&["ConnectorChangeResult"]),
            ProductMethod::ConversationSetProfile => Some(&["ConversationMutationResult"]),
            ProductMethod::ConnectorAuthorize => Some(&["ConnectorAuthorizeResult"]),
            ProductMethod::ConnectorRevoke => Some(&["ConnectorChangeResult"]),
            ProductMethod::GithubAppRead => Some(&["GithubAppReadResult"]),
            ProductMethod::GithubAppRegister => Some(&["GithubAppRegisterResult"]),
            ProductMethod::NessaCloudStatus => Some(&["NessaCloudStatus"]),
            ProductMethod::NessaCloudSignIn => Some(&["NessaCloudStatus"]),
            ProductMethod::NessaCloudCancelSignIn => Some(&["NessaCloudStatus"]),
            ProductMethod::NessaCloudDisconnect => Some(&["NessaCloudStatus"]),
            ProductMethod::NessaCloudHooksList => Some(&["NessaCloudHooksListResult"]),
            ProductMethod::NessaCloudHooksCreate => Some(&["NessaCloudHookCreateResult"]),
            ProductMethod::NessaCloudHooksSetSigningSecret => Some(&["NessaCloudHooksListResult"]),
            ProductMethod::NessaCloudHooksRevoke => Some(&["NessaCloudHooksListResult"]),
            ProductMethod::NessaCloudHooksDeadLetters => Some(&["NessaCloudDeadLettersResult"]),
            ProductMethod::NessaCloudHooksDismissDeadLetter => {
                Some(&["NessaCloudDeadLettersResult"])
            }
            ProductMethod::ArtifactCreate => Some(&["ArtifactPlacement"]),
            ProductMethod::ArtifactRename => Some(&["ArtifactPlacement"]),
            ProductMethod::ArtifactMove => Some(&["ArtifactPlacement"]),
            ProductMethod::ArtifactDelete => Some(&["LibraryChangeResult"]),
            ProductMethod::ArtifactChats => Some(&["ArtifactChatsResult"]),
            ProductMethod::ArtifactLink => Some(&["LibraryChangeResult"]),
            ProductMethod::ArtifactUnlink => Some(&["LibraryChangeResult"]),
            ProductMethod::ArtifactFollow => Some(&["EmptyResult"]),
            ProductMethod::FolderList => Some(&["FolderListResult"]),
            ProductMethod::FolderCreate => Some(&["FolderChangeResult"]),
            ProductMethod::FolderRename => Some(&["FolderChangeResult"]),
            ProductMethod::FolderMove => Some(&["FolderChangeResult"]),
            ProductMethod::FolderDelete => Some(&["LibraryChangeResult"]),
            ProductMethod::DocJoin => Some(&["DocJoinResult"]),
            ProductMethod::DocKeep => Some(&["DocKeepResult"]),
            ProductMethod::DocPersonKey => Some(&["DocPersonKeyResult"]),
            ProductMethod::DocPart => Some(&["DocPartResult"]),
            ProductMethod::DocChange => Some(&["DocChangeResult"]),
            ProductMethod::DocPresence => Some(&["EmptyResult"]),
            ProductMethod::DocDone => Some(&["DocDoneResult"]),
            ProductMethod::DocLeave => Some(&["EmptyResult"]),
            ProductMethod::PageList => Some(&["PageListResult"]),
            ProductMethod::PageFind => Some(&["PageFindResult"]),
            ProductMethod::PageRead => Some(&["PageResult"]),
            ProductMethod::PageReleases => Some(&["PageReleasesResult"]),
            ProductMethod::PageSaves => Some(&["PageSavesResult"]),
            ProductMethod::PageVisits => Some(&["PageVisitsResult"]),
            ProductMethod::PagePublish => Some(&["PageChangeResult"]),
            ProductMethod::PageRestore => Some(&["PageChangeResult"]),
            ProductMethod::PageRestoreSave => Some(&["PageRestoreSaveResult"]),
            ProductMethod::PageSetAccess => Some(&["PageChangeResult"]),
            ProductMethod::PageReplaceLink => Some(&["PageChangeResult"]),
            ProductMethod::PageSetOptions => Some(&["PageChangeResult"]),
            ProductMethod::PageSetLive => Some(&["PageChangeResult"]),
            ProductMethod::PageSetServerUnlock => Some(&["PageChangeResult"]),
            ProductMethod::PageTakeDown => Some(&["PageChangeResult"]),
            ProductMethod::PageDelete => Some(&["PageDeleteResult"]),
            ProductMethod::PageInvite => Some(&["PagePersonResult"]),
            ProductMethod::PageSetRole => Some(&["PagePersonResult"]),
            ProductMethod::PageRemovePerson => Some(&["PageRemovePersonResult"]),
            ProductMethod::PagePublishDraft => Some(&["PageChangeResult"]),
            ProductMethod::PageCloseDraft => Some(&["PageChangeResult"]),
            ProductMethod::PagePeople => Some(&["PagePeopleResult"]),
            ProductMethod::PageCopy => Some(&["PageArtifactResult"]),
            ProductMethod::PageCheckOut => Some(&["PageArtifactResult"]),
            ProductMethod::PageStanding => Some(&["PageStandingResult"]),
            ProductMethod::CopiesStatus => Some(&["CopiesStatus"]),
            ProductMethod::CopiesSet => Some(&["CopiesChangeResult"]),
            ProductMethod::CopiesSetArtifact => Some(&["CopiesChangeResult"]),
            ProductMethod::CopiesComputers => Some(&["CopiesComputersResult"]),
            ProductMethod::CopiesList => Some(&["CopiesListResult"]),
            ProductMethod::CopiesFind => Some(&["CopiesFindResult"]),
            ProductMethod::CopiesRead => Some(&["CopiesReadResult"]),
            ProductMethod::AccountKeyStatus => Some(&["AccountKeyStatus"]),
            ProductMethod::AccountKeyCreate => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyRequestApproval => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyConfirmRequest => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyCancelRequest => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyApprovals => Some(&["AccountKeyApprovalsResult"]),
            ProductMethod::AccountKeyApprove => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyDeny => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyRecover => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyDevices => Some(&["AccountKeyDevicesResult"]),
            ProductMethod::AccountKeyRemoveDevice => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyReplaceCode => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyAcceptReplaced => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeySetServerAccess => Some(&["AccountKeyChangeResult"]),
            ProductMethod::AccountKeyUnlocks => Some(&["AccountKeyUnlocksResult"]),
            ProductMethod::NessaCloudUsage => Some(&["CloudUsage"]),
            ProductMethod::ComputeAccounts => Some(&["ComputeAccounts"]),
            ProductMethod::ComputeConnect => Some(&["ComputeAccounts"]),
            ProductMethod::ComputeDisconnect => Some(&["ComputeAccounts"]),
            ProductMethod::ComputePrices => Some(&["ComputePrices"]),
            ProductMethod::ComputeOffers => Some(&["ComputeOffers"]),
            ProductMethod::ComputeGroups => Some(&["ComputeGroups"]),
            ProductMethod::ComputeGroup => Some(&["ComputeGroup"]),
            ProductMethod::ComputeStart => Some(&["ComputeGroup"]),
            ProductMethod::ComputeStop => Some(&["ComputeStopResult"]),
            ProductMethod::ComputeAddresses => Some(&["ComputeAddresses"]),
            ProductMethod::ComputeRun => Some(&["ComputeRunResult"]),
            ProductMethod::ComputeStartJob => Some(&["EmptyResult"]),
            ProductMethod::ComputeReadJob => Some(&["ComputeJobRead"]),
            ProductMethod::ComputeStopJob => Some(&["EmptyResult"]),
        }
    }

    /// Decode `params` into this method's declared params type. A method
    /// whose manifest params are `null` takes an empty object.
    pub fn decode_params(self, params: Value) -> Result<ProductParams, ParamsRefused> {
        Ok(match self {
            ProductMethod::SessionAuthenticate => {
                ProductParams::SessionAuthenticate(decode::<methods::SessionAuthenticate>(params)?)
            }
            ProductMethod::AuthSession => {
                decode::<methods::AuthSession>(params)?;
                ProductParams::AuthSession
            }
            ProductMethod::SessionRefresh => {
                ProductParams::SessionRefresh(decode::<methods::SessionRefresh>(params)?)
            }
            ProductMethod::ServerHealth => {
                decode::<methods::ServerHealth>(params)?;
                ProductParams::ServerHealth
            }
            ProductMethod::ServerReach => {
                decode::<methods::ServerReach>(params)?;
                ProductParams::ServerReach
            }
            ProductMethod::ProvidersCloseIssue => {
                ProductParams::ProvidersCloseIssue(decode::<methods::ProvidersCloseIssue>(params)?)
            }
            ProductMethod::ProvidersProbe => {
                ProductParams::ProvidersProbe(decode::<methods::ProvidersProbe>(params)?)
            }
            ProductMethod::ServerActivity => {
                decode::<methods::ServerActivity>(params)?;
                ProductParams::ServerActivity
            }
            ProductMethod::ServerDrain => {
                decode::<methods::ServerDrain>(params)?;
                ProductParams::ServerDrain
            }
            ProductMethod::ServerReopen => {
                decode::<methods::ServerReopen>(params)?;
                ProductParams::ServerReopen
            }
            ProductMethod::CredentialIssue => {
                ProductParams::CredentialIssue(decode::<methods::CredentialIssue>(params)?)
            }
            ProductMethod::CredentialIssueWindow => {
                ProductParams::CredentialIssueWindow(decode::<methods::CredentialIssueWindow>(
                    params,
                )?)
            }
            ProductMethod::CredentialList => {
                ProductParams::CredentialList(decode::<methods::CredentialList>(params)?)
            }
            ProductMethod::CredentialRevoke => {
                ProductParams::CredentialRevoke(decode::<methods::CredentialRevoke>(params)?)
            }
            ProductMethod::GroupList => {
                decode::<methods::GroupList>(params)?;
                ProductParams::GroupList
            }
            ProductMethod::GroupMembers => {
                ProductParams::GroupMembers(decode::<methods::GroupMembers>(params)?)
            }
            ProductMethod::GroupCreate => {
                ProductParams::GroupCreate(decode::<methods::GroupCreate>(params)?)
            }
            ProductMethod::PersonRename => {
                ProductParams::PersonRename(decode::<methods::PersonRename>(params)?)
            }
            ProductMethod::PersonMembership => {
                decode::<methods::PersonMembership>(params)?;
                ProductParams::PersonMembership
            }
            ProductMethod::PersonInvite => {
                ProductParams::PersonInvite(decode::<methods::PersonInvite>(params)?)
            }
            ProductMethod::PersonInvites => {
                ProductParams::PersonInvites(decode::<methods::PersonInvites>(params)?)
            }
            ProductMethod::PersonWithdrawInvite => {
                ProductParams::PersonWithdrawInvite(decode::<methods::PersonWithdrawInvite>(
                    params,
                )?)
            }
            ProductMethod::PersonRemove => {
                ProductParams::PersonRemove(decode::<methods::PersonRemove>(params)?)
            }
            ProductMethod::PersonRestore => {
                ProductParams::PersonRestore(decode::<methods::PersonRestore>(params)?)
            }
            ProductMethod::PersonSetRole => {
                ProductParams::PersonSetRole(decode::<methods::PersonSetRole>(params)?)
            }
            ProductMethod::GroupRename => {
                ProductParams::GroupRename(decode::<methods::GroupRename>(params)?)
            }
            ProductMethod::GroupMove => {
                ProductParams::GroupMove(decode::<methods::GroupMove>(params)?)
            }
            ProductMethod::GroupDelete => {
                ProductParams::GroupDelete(decode::<methods::GroupDelete>(params)?)
            }
            ProductMethod::GroupAddMember => {
                ProductParams::GroupAddMember(decode::<methods::GroupAddMember>(params)?)
            }
            ProductMethod::GroupRemoveMember => {
                ProductParams::GroupRemoveMember(decode::<methods::GroupRemoveMember>(params)?)
            }
            ProductMethod::BrowserLoginCode => {
                decode::<methods::BrowserLoginCode>(params)?;
                ProductParams::BrowserLoginCode
            }
            ProductMethod::ConversationCreate => {
                ProductParams::ConversationCreate(decode::<methods::ConversationCreate>(params)?)
            }
            ProductMethod::ConversationRead => {
                ProductParams::ConversationRead(decode::<methods::ConversationRead>(params)?)
            }
            ProductMethod::ConversationRecordsHead => ProductParams::ConversationRecordsHead(
                decode::<methods::ConversationRecordsHead>(params)?,
            ),
            ProductMethod::ConversationRecordsPage => ProductParams::ConversationRecordsPage(
                decode::<methods::ConversationRecordsPage>(params)?,
            ),
            ProductMethod::ConversationList => {
                ProductParams::ConversationList(decode::<methods::ConversationList>(params)?)
            }
            ProductMethod::ConversationObserve => {
                ProductParams::ConversationObserve(decode::<methods::ConversationObserve>(params)?)
            }
            ProductMethod::ConversationSend => {
                ProductParams::ConversationSend(decode::<methods::ConversationSend>(params)?)
            }
            ProductMethod::ConversationSteer => {
                ProductParams::ConversationSteer(decode::<methods::ConversationSteer>(params)?)
            }
            ProductMethod::ConversationRemove => {
                ProductParams::ConversationRemove(decode::<methods::ConversationRemove>(params)?)
            }
            ProductMethod::ConversationStop => {
                ProductParams::ConversationStop(decode::<methods::ConversationStop>(params)?)
            }
            ProductMethod::ConversationReceipt => {
                ProductParams::ConversationReceipt(decode::<methods::ConversationReceipt>(params)?)
            }
            ProductMethod::ConversationMessage => {
                ProductParams::ConversationMessage(decode::<methods::ConversationMessage>(params)?)
            }
            ProductMethod::ConversationMessageStatus => {
                ProductParams::ConversationMessageStatus(decode::<
                    methods::ConversationMessageStatus,
                >(params)?)
            }
            ProductMethod::ConversationAnswer => {
                ProductParams::ConversationAnswer(decode::<methods::ConversationAnswer>(params)?)
            }
            ProductMethod::ConversationPermissionReview => {
                ProductParams::ConversationPermissionReview(decode::<
                    methods::ConversationPermissionReview,
                >(params)?)
            }
            ProductMethod::ConversationQuestionReview => {
                ProductParams::ConversationQuestionReview(decode::<
                    methods::ConversationQuestionReview,
                >(params)?)
            }
            ProductMethod::ConversationAnswerQuestion => {
                ProductParams::ConversationAnswerQuestion(decode::<
                    methods::ConversationAnswerQuestion,
                >(params)?)
            }
            ProductMethod::ConversationCancel => {
                ProductParams::ConversationCancel(decode::<methods::ConversationCancel>(params)?)
            }
            ProductMethod::ConversationClose => {
                ProductParams::ConversationClose(decode::<methods::ConversationClose>(params)?)
            }
            ProductMethod::ConversationArchive => {
                ProductParams::ConversationArchive(decode::<methods::ConversationArchive>(params)?)
            }
            ProductMethod::ConversationUnarchive => {
                ProductParams::ConversationUnarchive(decode::<methods::ConversationUnarchive>(
                    params,
                )?)
            }
            ProductMethod::ConversationRename => {
                ProductParams::ConversationRename(decode::<methods::ConversationRename>(params)?)
            }
            ProductMethod::ConversationDecisions => {
                ProductParams::ConversationDecisions(decode::<methods::ConversationDecisions>(
                    params,
                )?)
            }
            ProductMethod::ConversationPauseAutoPick => {
                ProductParams::ConversationPauseAutoPick(decode::<
                    methods::ConversationPauseAutoPick,
                >(params)?)
            }
            ProductMethod::DecisionExplain => {
                ProductParams::DecisionExplain(decode::<methods::DecisionExplain>(params)?)
            }
            ProductMethod::DecisionLog => {
                ProductParams::DecisionLog(decode::<methods::DecisionLog>(params)?)
            }
            ProductMethod::DecisionOverview => {
                ProductParams::DecisionOverview(decode::<methods::DecisionOverview>(params)?)
            }
            ProductMethod::DecisionHelperSettings => ProductParams::DecisionHelperSettings(
                decode::<methods::DecisionHelperSettings>(params)?,
            ),
            ProductMethod::DecisionSetHelper => {
                ProductParams::DecisionSetHelper(decode::<methods::DecisionSetHelper>(params)?)
            }
            ProductMethod::DecisionHelperQueue => {
                ProductParams::DecisionHelperQueue(decode::<methods::DecisionHelperQueue>(params)?)
            }
            ProductMethod::DecisionShowAnyway => {
                ProductParams::DecisionShowAnyway(decode::<methods::DecisionShowAnyway>(params)?)
            }
            ProductMethod::DecisionForgetNote => {
                ProductParams::DecisionForgetNote(decode::<methods::DecisionForgetNote>(params)?)
            }
            ProductMethod::ProjectRules => {
                ProductParams::ProjectRules(decode::<methods::ProjectRules>(params)?)
            }
            ProductMethod::RuleChange => {
                ProductParams::RuleChange(decode::<methods::RuleChange>(params)?)
            }
            ProductMethod::ConversationDelete => {
                ProductParams::ConversationDelete(decode::<methods::ConversationDelete>(params)?)
            }
            ProductMethod::ConversationReorder => {
                ProductParams::ConversationReorder(decode::<methods::ConversationReorder>(params)?)
            }
            ProductMethod::ArtifactRead => {
                ProductParams::ArtifactRead(decode::<methods::ArtifactRead>(params)?)
            }
            ProductMethod::ArtifactGet => {
                ProductParams::ArtifactGet(decode::<methods::ArtifactGet>(params)?)
            }
            ProductMethod::ArtifactVersions => {
                ProductParams::ArtifactVersions(decode::<methods::ArtifactVersions>(params)?)
            }
            ProductMethod::ArtifactLibrary => {
                ProductParams::ArtifactLibrary(decode::<methods::ArtifactLibrary>(params)?)
            }
            ProductMethod::ArtifactOpened => {
                ProductParams::ArtifactOpened(decode::<methods::ArtifactOpened>(params)?)
            }
            ProductMethod::ArtifactRevise => {
                ProductParams::ArtifactRevise(decode::<methods::ArtifactRevise>(params)?)
            }
            ProductMethod::ArtifactSave => {
                ProductParams::ArtifactSave(decode::<methods::ArtifactSave>(params)?)
            }
            ProductMethod::TabOpen => ProductParams::TabOpen(decode::<methods::TabOpen>(params)?),
            ProductMethod::RecordList => {
                ProductParams::RecordList(decode::<methods::RecordList>(params)?)
            }
            ProductMethod::RecordRead => {
                ProductParams::RecordRead(decode::<methods::RecordRead>(params)?)
            }
            ProductMethod::RecordWrite => {
                ProductParams::RecordWrite(decode::<methods::RecordWrite>(params)?)
            }
            ProductMethod::RecordDelete => {
                ProductParams::RecordDelete(decode::<methods::RecordDelete>(params)?)
            }
            ProductMethod::ReferenceOpen => {
                ProductParams::ReferenceOpen(decode::<methods::ReferenceOpen>(params)?)
            }
            ProductMethod::ArtifactComments => {
                ProductParams::ArtifactComments(decode::<methods::ArtifactComments>(params)?)
            }
            ProductMethod::ArtifactReplies => {
                ProductParams::ArtifactReplies(decode::<methods::ArtifactReplies>(params)?)
            }
            ProductMethod::ArtifactComment => {
                ProductParams::ArtifactComment(decode::<methods::ArtifactComment>(params)?)
            }
            ProductMethod::ArtifactReply => {
                ProductParams::ArtifactReply(decode::<methods::ArtifactReply>(params)?)
            }
            ProductMethod::ArtifactResolve => {
                ProductParams::ArtifactResolve(decode::<methods::ArtifactResolve>(params)?)
            }
            ProductMethod::AttachmentBegin => {
                ProductParams::AttachmentBegin(decode::<methods::AttachmentBegin>(params)?)
            }
            ProductMethod::AttachmentWrite => {
                ProductParams::AttachmentWrite(decode::<methods::AttachmentWrite>(params)?)
            }
            ProductMethod::AgentAccountList => {
                decode::<methods::AgentAccountList>(params)?;
                ProductParams::AgentAccountList
            }
            ProductMethod::AgentAccountAdd => {
                ProductParams::AgentAccountAdd(decode::<methods::AgentAccountAdd>(params)?)
            }
            ProductMethod::AgentAccountRename => {
                ProductParams::AgentAccountRename(decode::<methods::AgentAccountRename>(params)?)
            }
            ProductMethod::AgentAccountSetDefault => ProductParams::AgentAccountSetDefault(
                decode::<methods::AgentAccountSetDefault>(params)?,
            ),
            ProductMethod::AgentAccountSetKey => {
                ProductParams::AgentAccountSetKey(decode::<methods::AgentAccountSetKey>(params)?)
            }
            ProductMethod::AgentAccountRemove => {
                ProductParams::AgentAccountRemove(decode::<methods::AgentAccountRemove>(params)?)
            }
            ProductMethod::AgentAccountSignInCommand => {
                ProductParams::AgentAccountSignInCommand(decode::<
                    methods::AgentAccountSignInCommand,
                >(params)?)
            }
            ProductMethod::AgentsList => {
                decode::<methods::AgentsList>(params)?;
                ProductParams::AgentsList
            }
            ProductMethod::AgentsDescribe => {
                decode::<methods::AgentsDescribe>(params)?;
                ProductParams::AgentsDescribe
            }
            ProductMethod::AgentsApplyLaunchSources => ProductParams::AgentsApplyLaunchSources(
                decode::<methods::AgentsApplyLaunchSources>(params)?,
            ),
            ProductMethod::AgentsSetLaunchSource => {
                ProductParams::AgentsSetLaunchSource(decode::<methods::AgentsSetLaunchSource>(
                    params,
                )?)
            }
            ProductMethod::AgentsSetNativeHooks => {
                ProductParams::AgentsSetNativeHooks(decode::<methods::AgentsSetNativeHooks>(
                    params,
                )?)
            }
            ProductMethod::AgentsFollow => {
                ProductParams::AgentsFollow(decode::<methods::AgentsFollow>(params)?)
            }
            ProductMethod::FollowsStop => {
                ProductParams::FollowsStop(decode::<methods::FollowsStop>(params)?)
            }
            ProductMethod::AgentsRuntimeStatus => {
                decode::<methods::AgentsRuntimeStatus>(params)?;
                ProductParams::AgentsRuntimeStatus
            }
            ProductMethod::AgentsRecheckRuntimes => {
                ProductParams::AgentsRecheckRuntimes(decode::<methods::AgentsRecheckRuntimes>(
                    params,
                )?)
            }
            ProductMethod::AgentsSetExecutablePath => ProductParams::AgentsSetExecutablePath(
                decode::<methods::AgentsSetExecutablePath>(params)?,
            ),
            ProductMethod::AgentsSetEnabled => {
                ProductParams::AgentsSetEnabled(decode::<methods::AgentsSetEnabled>(params)?)
            }
            ProductMethod::ConversationSetApprovalMode => {
                ProductParams::ConversationSetApprovalMode(decode::<
                    methods::ConversationSetApprovalMode,
                >(params)?)
            }
            ProductMethod::ConversationSetUsageLimitAutoContinue => {
                ProductParams::ConversationSetUsageLimitAutoContinue(decode::<
                    methods::ConversationSetUsageLimitAutoContinue,
                >(params)?)
            }
            ProductMethod::ConversationCatalogueHead => {
                ProductParams::ConversationCatalogueHead(decode::<
                    methods::ConversationCatalogueHead,
                >(params)?)
            }
            ProductMethod::ConversationCatalogueManifest => {
                ProductParams::ConversationCatalogueManifest(decode::<
                    methods::ConversationCatalogueManifest,
                >(params)?)
            }
            ProductMethod::ConversationCatalogueResolve => {
                ProductParams::ConversationCatalogueResolve(decode::<
                    methods::ConversationCatalogueResolve,
                >(params)?)
            }
            ProductMethod::McpCallTool => {
                ProductParams::McpCallTool(decode::<methods::McpCallTool>(params)?)
            }
            ProductMethod::McpReadResource => {
                ProductParams::McpReadResource(decode::<methods::McpReadResource>(params)?)
            }
            ProductMethod::McpReleaseApp => {
                ProductParams::McpReleaseApp(decode::<methods::McpReleaseApp>(params)?)
            }
            ProductMethod::McpSendMessage => {
                ProductParams::McpSendMessage(decode::<methods::McpSendMessage>(params)?)
            }
            ProductMethod::McpUpdateModelContext => {
                ProductParams::McpUpdateModelContext(decode::<methods::McpUpdateModelContext>(
                    params,
                )?)
            }
            ProductMethod::McpServersList => {
                decode::<methods::McpServersList>(params)?;
                ProductParams::McpServersList
            }
            ProductMethod::McpServersSave => {
                ProductParams::McpServersSave(decode::<methods::McpServersSave>(params)?)
            }
            ProductMethod::McpServersRemove => {
                ProductParams::McpServersRemove(decode::<methods::McpServersRemove>(params)?)
            }
            ProductMethod::McpServersInspect => {
                ProductParams::McpServersInspect(decode::<methods::McpServersInspect>(params)?)
            }
            ProductMethod::McpServersAuthorize => {
                ProductParams::McpServersAuthorize(decode::<methods::McpServersAuthorize>(params)?)
            }
            ProductMethod::McpServersRevoke => {
                ProductParams::McpServersRevoke(decode::<methods::McpServersRevoke>(params)?)
            }
            ProductMethod::AppsTrusted => {
                decode::<methods::AppsTrusted>(params)?;
                ProductParams::AppsTrusted
            }
            ProductMethod::AppsUntrust => {
                ProductParams::AppsUntrust(decode::<methods::AppsUntrust>(params)?)
            }
            ProductMethod::AppsStarter => {
                ProductParams::AppsStarter(decode::<methods::AppsStarter>(params)?)
            }
            ProductMethod::AppsReview => {
                ProductParams::AppsReview(decode::<methods::AppsReview>(params)?)
            }
            ProductMethod::AppsInstall => {
                ProductParams::AppsInstall(decode::<methods::AppsInstall>(params)?)
            }
            ProductMethod::AppsUpdate => {
                ProductParams::AppsUpdate(decode::<methods::AppsUpdate>(params)?)
            }
            ProductMethod::AppsInstalled => {
                decode::<methods::AppsInstalled>(params)?;
                ProductParams::AppsInstalled
            }
            ProductMethod::AppsRead => {
                ProductParams::AppsRead(decode::<methods::AppsRead>(params)?)
            }
            ProductMethod::AppsCatalogue => {
                decode::<methods::AppsCatalogue>(params)?;
                ProductParams::AppsCatalogue
            }
            ProductMethod::AppsCatalogueRead => {
                ProductParams::AppsCatalogueRead(decode::<methods::AppsCatalogueRead>(params)?)
            }
            ProductMethod::AppsUninstall => {
                ProductParams::AppsUninstall(decode::<methods::AppsUninstall>(params)?)
            }
            ProductMethod::AppsApproveVersion => {
                ProductParams::AppsApproveVersion(decode::<methods::AppsApproveVersion>(params)?)
            }
            ProductMethod::AppsBlockSource => {
                ProductParams::AppsBlockSource(decode::<methods::AppsBlockSource>(params)?)
            }
            ProductMethod::AppsSetMounted => {
                ProductParams::AppsSetMounted(decode::<methods::AppsSetMounted>(params)?)
            }
            ProductMethod::AppsPermissions => {
                ProductParams::AppsPermissions(decode::<methods::AppsPermissions>(params)?)
            }
            ProductMethod::AppsSetPermission => {
                ProductParams::AppsSetPermission(decode::<methods::AppsSetPermission>(params)?)
            }
            ProductMethod::AppsIssueCredential => {
                ProductParams::AppsIssueCredential(decode::<methods::AppsIssueCredential>(params)?)
            }
            ProductMethod::AppsRevokeCredentials => {
                ProductParams::AppsRevokeCredentials(decode::<methods::AppsRevokeCredentials>(
                    params,
                )?)
            }
            ProductMethod::AppsStop => {
                ProductParams::AppsStop(decode::<methods::AppsStop>(params)?)
            }
            ProductMethod::AppsTransferBegin => {
                ProductParams::AppsTransferBegin(decode::<methods::AppsTransferBegin>(params)?)
            }
            ProductMethod::AppsTransferWrite => {
                ProductParams::AppsTransferWrite(decode::<methods::AppsTransferWrite>(params)?)
            }
            ProductMethod::AppsTransferRead => {
                ProductParams::AppsTransferRead(decode::<methods::AppsTransferRead>(params)?)
            }
            ProductMethod::PhoneEndpoint => {
                ProductParams::PhoneEndpoint(decode::<methods::PhoneEndpoint>(params)?)
            }
            ProductMethod::PhoneAuthorize => {
                ProductParams::PhoneAuthorize(decode::<methods::PhoneAuthorize>(params)?)
            }
            ProductMethod::PhoneStatus => {
                ProductParams::PhoneStatus(decode::<methods::PhoneStatus>(params)?)
            }
            ProductMethod::PairingCreate => {
                ProductParams::PairingCreate(decode::<methods::PairingCreate>(params)?)
            }
            ProductMethod::PairingPending => {
                decode::<methods::PairingPending>(params)?;
                ProductParams::PairingPending
            }
            ProductMethod::PairingStatus => {
                ProductParams::PairingStatus(decode::<methods::PairingStatus>(params)?)
            }
            ProductMethod::PairingApprove => {
                ProductParams::PairingApprove(decode::<methods::PairingApprove>(params)?)
            }
            ProductMethod::PairingDeny => {
                ProductParams::PairingDeny(decode::<methods::PairingDeny>(params)?)
            }
            ProductMethod::PairingCancel => {
                ProductParams::PairingCancel(decode::<methods::PairingCancel>(params)?)
            }
            ProductMethod::PairingSetLinking => {
                ProductParams::PairingSetLinking(decode::<methods::PairingSetLinking>(params)?)
            }
            ProductMethod::PairingSetTunnel => {
                ProductParams::PairingSetTunnel(decode::<methods::PairingSetTunnel>(params)?)
            }
            ProductMethod::PairingTunnel => {
                decode::<methods::PairingTunnel>(params)?;
                ProductParams::PairingTunnel
            }
            ProductMethod::GithubLiveEvents => {
                ProductParams::GithubLiveEvents(decode::<methods::GithubLiveEvents>(params)?)
            }
            ProductMethod::GithubStatus => {
                decode::<methods::GithubStatus>(params)?;
                ProductParams::GithubStatus
            }
            ProductMethod::GithubConnect => {
                decode::<methods::GithubConnect>(params)?;
                ProductParams::GithubConnect
            }
            ProductMethod::DevicesList => {
                decode::<methods::DevicesList>(params)?;
                ProductParams::DevicesList
            }
            ProductMethod::GithubCancel => {
                decode::<methods::GithubCancel>(params)?;
                ProductParams::GithubCancel
            }
            ProductMethod::GithubDisconnect => {
                decode::<methods::GithubDisconnect>(params)?;
                ProductParams::GithubDisconnect
            }
            ProductMethod::GithubRepositories => {
                decode::<methods::GithubRepositories>(params)?;
                ProductParams::GithubRepositories
            }
            ProductMethod::GithubFeed => {
                ProductParams::GithubFeed(decode::<methods::GithubFeed>(params)?)
            }
            ProductMethod::GithubComments => {
                ProductParams::GithubComments(decode::<methods::GithubComments>(params)?)
            }
            ProductMethod::GithubAddComment => {
                ProductParams::GithubAddComment(decode::<methods::GithubAddComment>(params)?)
            }
            ProductMethod::GithubReactComment => {
                ProductParams::GithubReactComment(decode::<methods::GithubReactComment>(params)?)
            }
            ProductMethod::GithubUnreactComment => {
                ProductParams::GithubUnreactComment(decode::<methods::GithubUnreactComment>(
                    params,
                )?)
            }
            ProductMethod::PeerEnroll => {
                ProductParams::PeerEnroll(decode::<methods::PeerEnroll>(params)?)
            }
            ProductMethod::PeerList => {
                decode::<methods::PeerList>(params)?;
                ProductParams::PeerList
            }
            ProductMethod::PeerForget => {
                ProductParams::PeerForget(decode::<methods::PeerForget>(params)?)
            }
            ProductMethod::PeerRelay => {
                ProductParams::PeerRelay(decode::<methods::PeerRelay>(params)?)
            }
            ProductMethod::PeerFollow => {
                ProductParams::PeerFollow(decode::<methods::PeerFollow>(params)?)
            }
            ProductMethod::RemoteList => {
                decode::<methods::RemoteList>(params)?;
                ProductParams::RemoteList
            }
            ProductMethod::RemoteAdd => {
                ProductParams::RemoteAdd(decode::<methods::RemoteAdd>(params)?)
            }
            ProductMethod::RemoteRemove => {
                ProductParams::RemoteRemove(decode::<methods::RemoteRemove>(params)?)
            }
            ProductMethod::RemoteCredential => {
                ProductParams::RemoteCredential(decode::<methods::RemoteCredential>(params)?)
            }
            ProductMethod::GrantsSubscribe => {
                ProductParams::GrantsSubscribe(decode::<methods::GrantsSubscribe>(params)?)
            }
            ProductMethod::GrantsPage => {
                ProductParams::GrantsPage(decode::<methods::GrantsPage>(params)?)
            }
            ProductMethod::GrantsUnsubscribe => {
                ProductParams::GrantsUnsubscribe(decode::<methods::GrantsUnsubscribe>(params)?)
            }
            ProductMethod::ConversationSubscribe => {
                ProductParams::ConversationSubscribe(decode::<methods::ConversationSubscribe>(
                    params,
                )?)
            }
            ProductMethod::ConversationSubscribeList => {
                ProductParams::ConversationSubscribeList(decode::<
                    methods::ConversationSubscribeList,
                >(params)?)
            }
            ProductMethod::ConversationUnsubscribe => ProductParams::ConversationUnsubscribe(
                decode::<methods::ConversationUnsubscribe>(params)?,
            ),
            ProductMethod::ConversationShare => {
                ProductParams::ConversationShare(decode::<methods::ConversationShare>(params)?)
            }
            ProductMethod::ConversationUnshare => {
                ProductParams::ConversationUnshare(decode::<methods::ConversationUnshare>(params)?)
            }
            ProductMethod::ConversationShares => {
                ProductParams::ConversationShares(decode::<methods::ConversationShares>(params)?)
            }
            ProductMethod::DirectoryShare => {
                ProductParams::DirectoryShare(decode::<methods::DirectoryShare>(params)?)
            }
            ProductMethod::DirectoryRevoke => {
                ProductParams::DirectoryRevoke(decode::<methods::DirectoryRevoke>(params)?)
            }
            ProductMethod::DirectoryGrants => {
                ProductParams::DirectoryGrants(decode::<methods::DirectoryGrants>(params)?)
            }
            ProductMethod::ConversationPermissionRules => {
                ProductParams::ConversationPermissionRules(decode::<
                    methods::ConversationPermissionRules,
                >(params)?)
            }
            ProductMethod::ConversationRevokePermissionRule => {
                ProductParams::ConversationRevokePermissionRule(decode::<
                    methods::ConversationRevokePermissionRule,
                >(params)?)
            }
            ProductMethod::WorkspacePublish => {
                ProductParams::WorkspacePublish(decode::<methods::WorkspacePublish>(params)?)
            }
            ProductMethod::WorkspaceAnswer => {
                ProductParams::WorkspaceAnswer(decode::<methods::WorkspaceAnswer>(params)?)
            }
            ProductMethod::WorkspaceRead => {
                decode::<methods::WorkspaceRead>(params)?;
                ProductParams::WorkspaceRead
            }
            ProductMethod::WorkspaceArrange => {
                ProductParams::WorkspaceArrange(decode::<methods::WorkspaceArrange>(params)?)
            }
            ProductMethod::WorkspaceClosePane => {
                ProductParams::WorkspaceClosePane(decode::<methods::WorkspaceClosePane>(params)?)
            }
            ProductMethod::ChannelCreate => {
                ProductParams::ChannelCreate(decode::<methods::ChannelCreate>(params)?)
            }
            ProductMethod::OwnerTransfer => {
                ProductParams::OwnerTransfer(decode::<methods::OwnerTransfer>(params)?)
            }
            ProductMethod::OwnerChoices => {
                decode::<methods::OwnerChoices>(params)?;
                ProductParams::OwnerChoices
            }
            ProductMethod::OwnerPeople => {
                ProductParams::OwnerPeople(decode::<methods::OwnerPeople>(params)?)
            }
            ProductMethod::ChannelList => {
                ProductParams::ChannelList(decode::<methods::ChannelList>(params)?)
            }
            ProductMethod::ChannelSetCoordinator => {
                ProductParams::ChannelSetCoordinator(decode::<methods::ChannelSetCoordinator>(
                    params,
                )?)
            }
            ProductMethod::ChannelSetDefaults => {
                ProductParams::ChannelSetDefaults(decode::<methods::ChannelSetDefaults>(params)?)
            }
            ProductMethod::ChannelSetHome => {
                ProductParams::ChannelSetHome(decode::<methods::ChannelSetHome>(params)?)
            }
            ProductMethod::ChannelFolderPack => {
                ProductParams::ChannelFolderPack(decode::<methods::ChannelFolderPack>(params)?)
            }
            ProductMethod::ChannelFolderRead => {
                ProductParams::ChannelFolderRead(decode::<methods::ChannelFolderRead>(params)?)
            }
            ProductMethod::ChannelIcon => {
                ProductParams::ChannelIcon(decode::<methods::ChannelIcon>(params)?)
            }
            ProductMethod::ChannelFolderSeed => {
                ProductParams::ChannelFolderSeed(decode::<methods::ChannelFolderSeed>(params)?)
            }
            ProductMethod::ReplyStyleRead => {
                ProductParams::ReplyStyleRead(decode::<methods::ReplyStyleRead>(params)?)
            }
            ProductMethod::ReplyStyleSet => {
                ProductParams::ReplyStyleSet(decode::<methods::ReplyStyleSet>(params)?)
            }
            ProductMethod::ConversationSubscribeEvents => {
                ProductParams::ConversationSubscribeEvents(decode::<
                    methods::ConversationSubscribeEvents,
                >(params)?)
            }
            ProductMethod::ConversationReadEarlier => ProductParams::ConversationReadEarlier(
                decode::<methods::ConversationReadEarlier>(params)?,
            ),
            ProductMethod::ConversationWhoami => {
                ProductParams::ConversationWhoami(decode::<methods::ConversationWhoami>(params)?)
            }
            ProductMethod::ConversationReadTranscript => {
                ProductParams::ConversationReadTranscript(decode::<
                    methods::ConversationReadTranscript,
                >(params)?)
            }
            ProductMethod::ConversationSearchTranscript => {
                ProductParams::ConversationSearchTranscript(decode::<
                    methods::ConversationSearchTranscript,
                >(params)?)
            }
            ProductMethod::ConversationReadAttachment => {
                ProductParams::ConversationReadAttachment(decode::<
                    methods::ConversationReadAttachment,
                >(params)?)
            }
            ProductMethod::ConversationPeek => {
                ProductParams::ConversationPeek(decode::<methods::ConversationPeek>(params)?)
            }
            ProductMethod::ConversationSetModel => {
                ProductParams::ConversationSetModel(decode::<methods::ConversationSetModel>(
                    params,
                )?)
            }
            ProductMethod::ConversationSwitchAgent => ProductParams::ConversationSwitchAgent(
                decode::<methods::ConversationSwitchAgent>(params)?,
            ),
            ProductMethod::ConversationStartFresh => ProductParams::ConversationStartFresh(
                decode::<methods::ConversationStartFresh>(params)?,
            ),
            ProductMethod::ConversationFork => {
                ProductParams::ConversationFork(decode::<methods::ConversationFork>(params)?)
            }
            ProductMethod::VaultStatus => {
                decode::<methods::VaultStatus>(params)?;
                ProductParams::VaultStatus
            }
            ProductMethod::VaultSetup => {
                ProductParams::VaultSetup(decode::<methods::VaultSetup>(params)?)
            }
            ProductMethod::VaultUnlock => {
                ProductParams::VaultUnlock(decode::<methods::VaultUnlock>(params)?)
            }
            ProductMethod::VaultChangePassphrase => {
                ProductParams::VaultChangePassphrase(decode::<methods::VaultChangePassphrase>(
                    params,
                )?)
            }
            ProductMethod::VaultMakeRecoveryCode => {
                decode::<methods::VaultMakeRecoveryCode>(params)?;
                ProductParams::VaultMakeRecoveryCode
            }
            ProductMethod::VaultConfirmRecoveryCode => ProductParams::VaultConfirmRecoveryCode(
                decode::<methods::VaultConfirmRecoveryCode>(params)?,
            ),
            ProductMethod::VaultUnlockWithRecoveryCode => {
                ProductParams::VaultUnlockWithRecoveryCode(decode::<
                    methods::VaultUnlockWithRecoveryCode,
                >(params)?)
            }
            ProductMethod::VaultLock => {
                decode::<methods::VaultLock>(params)?;
                ProductParams::VaultLock
            }
            ProductMethod::BoatStatus => {
                decode::<methods::BoatStatus>(params)?;
                ProductParams::BoatStatus
            }
            ProductMethod::BoatSave => {
                ProductParams::BoatSave(decode::<methods::BoatSave>(params)?)
            }
            ProductMethod::BoatSignIn => {
                decode::<methods::BoatSignIn>(params)?;
                ProductParams::BoatSignIn
            }
            ProductMethod::BoatCancelSignIn => {
                decode::<methods::BoatCancelSignIn>(params)?;
                ProductParams::BoatCancelSignIn
            }
            ProductMethod::BoatDisconnect => {
                decode::<methods::BoatDisconnect>(params)?;
                ProductParams::BoatDisconnect
            }
            ProductMethod::Agent37Status => {
                decode::<methods::Agent37Status>(params)?;
                ProductParams::Agent37Status
            }
            ProductMethod::Agent37Save => {
                ProductParams::Agent37Save(decode::<methods::Agent37Save>(params)?)
            }
            ProductMethod::Agent37Disconnect => {
                decode::<methods::Agent37Disconnect>(params)?;
                ProductParams::Agent37Disconnect
            }
            ProductMethod::CloudRead => {
                decode::<methods::CloudRead>(params)?;
                ProductParams::CloudRead
            }
            ProductMethod::CloudChoose => {
                ProductParams::CloudChoose(decode::<methods::CloudChoose>(params)?)
            }
            ProductMethod::PreviewOpen => {
                ProductParams::PreviewOpen(decode::<methods::PreviewOpen>(params)?)
            }
            ProductMethod::CloudAwsProfiles => {
                decode::<methods::CloudAwsProfiles>(params)?;
                ProductParams::CloudAwsProfiles
            }
            ProductMethod::CloudAwsBegin => {
                ProductParams::CloudAwsBegin(decode::<methods::CloudAwsBegin>(params)?)
            }
            ProductMethod::CloudAwsRead => {
                decode::<methods::CloudAwsRead>(params)?;
                ProductParams::CloudAwsRead
            }
            ProductMethod::CloudAwsPlan => {
                ProductParams::CloudAwsPlan(decode::<methods::CloudAwsPlan>(params)?)
            }
            ProductMethod::CloudAwsBack => {
                ProductParams::CloudAwsBack(decode::<methods::CloudAwsBack>(params)?)
            }
            ProductMethod::CloudAwsApprove => {
                ProductParams::CloudAwsApprove(decode::<methods::CloudAwsApprove>(params)?)
            }
            ProductMethod::CloudAwsRemove => {
                ProductParams::CloudAwsRemove(decode::<methods::CloudAwsRemove>(params)?)
            }
            ProductMethod::CloudAwsAgain => {
                ProductParams::CloudAwsAgain(decode::<methods::CloudAwsAgain>(params)?)
            }
            ProductMethod::CloudAwsClose => {
                ProductParams::CloudAwsClose(decode::<methods::CloudAwsClose>(params)?)
            }
            ProductMethod::CloudAwsGateway => {
                ProductParams::CloudAwsGateway(decode::<methods::CloudAwsGateway>(params)?)
            }
            ProductMethod::CloudBoxesList => {
                decode::<methods::CloudBoxesList>(params)?;
                ProductParams::CloudBoxesList
            }
            ProductMethod::CloudBoxesCreate => {
                ProductParams::CloudBoxesCreate(decode::<methods::CloudBoxesCreate>(params)?)
            }
            ProductMethod::CloudBoxesEnsure => {
                ProductParams::CloudBoxesEnsure(decode::<methods::CloudBoxesEnsure>(params)?)
            }
            ProductMethod::CloudBoxesWake => {
                ProductParams::CloudBoxesWake(decode::<methods::CloudBoxesWake>(params)?)
            }
            ProductMethod::CloudBoxesSleep => {
                ProductParams::CloudBoxesSleep(decode::<methods::CloudBoxesSleep>(params)?)
            }
            ProductMethod::CloudBoxesRename => {
                ProductParams::CloudBoxesRename(decode::<methods::CloudBoxesRename>(params)?)
            }
            ProductMethod::CloudBoxesDelete => {
                ProductParams::CloudBoxesDelete(decode::<methods::CloudBoxesDelete>(params)?)
            }
            ProductMethod::ConversationWebhookCursor => {
                ProductParams::ConversationWebhookCursor(decode::<
                    methods::ConversationWebhookCursor,
                >(params)?)
            }
            ProductMethod::ConversationWebhookReset => ProductParams::ConversationWebhookReset(
                decode::<methods::ConversationWebhookReset>(params)?,
            ),
            ProductMethod::ConversationResetSandbox => ProductParams::ConversationResetSandbox(
                decode::<methods::ConversationResetSandbox>(params)?,
            ),
            ProductMethod::VoiceStatus => {
                decode::<methods::VoiceStatus>(params)?;
                ProductParams::VoiceStatus
            }
            ProductMethod::VoiceSaveKey => {
                ProductParams::VoiceSaveKey(decode::<methods::VoiceSaveKey>(params)?)
            }
            ProductMethod::VoiceForgetKey => {
                decode::<methods::VoiceForgetKey>(params)?;
                ProductParams::VoiceForgetKey
            }
            ProductMethod::VoiceStartCall => {
                ProductParams::VoiceStartCall(decode::<methods::VoiceStartCall>(params)?)
            }
            ProductMethod::VoiceRead => {
                ProductParams::VoiceRead(decode::<methods::VoiceRead>(params)?)
            }
            ProductMethod::VoiceRenewCall => {
                ProductParams::VoiceRenewCall(decode::<methods::VoiceRenewCall>(params)?)
            }
            ProductMethod::VoiceEndCall => {
                ProductParams::VoiceEndCall(decode::<methods::VoiceEndCall>(params)?)
            }
            ProductMethod::TerminalOpen => {
                ProductParams::TerminalOpen(decode::<methods::TerminalOpen>(params)?)
            }
            ProductMethod::TerminalList => {
                decode::<methods::TerminalList>(params)?;
                ProductParams::TerminalList
            }
            ProductMethod::TerminalAttach => {
                ProductParams::TerminalAttach(decode::<methods::TerminalAttach>(params)?)
            }
            ProductMethod::TerminalFocus => {
                ProductParams::TerminalFocus(decode::<methods::TerminalFocus>(params)?)
            }
            ProductMethod::TerminalFit => {
                ProductParams::TerminalFit(decode::<methods::TerminalFit>(params)?)
            }
            ProductMethod::TerminalDetach => {
                ProductParams::TerminalDetach(decode::<methods::TerminalDetach>(params)?)
            }
            ProductMethod::TerminalInput => {
                ProductParams::TerminalInput(decode::<methods::TerminalInput>(params)?)
            }
            ProductMethod::TerminalHistory => {
                ProductParams::TerminalHistory(decode::<methods::TerminalHistory>(params)?)
            }
            ProductMethod::TerminalRead => {
                ProductParams::TerminalRead(decode::<methods::TerminalRead>(params)?)
            }
            ProductMethod::TerminalClose => {
                ProductParams::TerminalClose(decode::<methods::TerminalClose>(params)?)
            }
            ProductMethod::TerminalRename => {
                ProductParams::TerminalRename(decode::<methods::TerminalRename>(params)?)
            }
            ProductMethod::TerminalResumeSettings => {
                decode::<methods::TerminalResumeSettings>(params)?;
                ProductParams::TerminalResumeSettings
            }
            ProductMethod::TerminalSetResumeSettings => {
                ProductParams::TerminalSetResumeSettings(decode::<
                    methods::TerminalSetResumeSettings,
                >(params)?)
            }
            ProductMethod::TerminalForgetSaved => {
                ProductParams::TerminalForgetSaved(decode::<methods::TerminalForgetSaved>(params)?)
            }
            ProductMethod::IssueCreate => {
                ProductParams::IssueCreate(decode::<methods::IssueCreate>(params)?)
            }
            ProductMethod::IssueList => {
                ProductParams::IssueList(decode::<methods::IssueList>(params)?)
            }
            ProductMethod::IssueRead => {
                ProductParams::IssueRead(decode::<methods::IssueRead>(params)?)
            }
            ProductMethod::IssueSlot => {
                ProductParams::IssueSlot(decode::<methods::IssueSlot>(params)?)
            }
            ProductMethod::IssueSlotCall => {
                ProductParams::IssueSlotCall(decode::<methods::IssueSlotCall>(params)?)
            }
            ProductMethod::IssueSlotClose => {
                ProductParams::IssueSlotClose(decode::<methods::IssueSlotClose>(params)?)
            }
            ProductMethod::IssueReadText => {
                ProductParams::IssueReadText(decode::<methods::IssueReadText>(params)?)
            }
            ProductMethod::IssueUpdate => {
                ProductParams::IssueUpdate(decode::<methods::IssueUpdate>(params)?)
            }
            ProductMethod::IssueSetStatus => {
                ProductParams::IssueSetStatus(decode::<methods::IssueSetStatus>(params)?)
            }
            ProductMethod::IssueHandOff => {
                ProductParams::IssueHandOff(decode::<methods::IssueHandOff>(params)?)
            }
            ProductMethod::IssueSetHelper => {
                ProductParams::IssueSetHelper(decode::<methods::IssueSetHelper>(params)?)
            }
            ProductMethod::IssueComment => {
                ProductParams::IssueComment(decode::<methods::IssueComment>(params)?)
            }
            ProductMethod::IssueLinkExternal => {
                ProductParams::IssueLinkExternal(decode::<methods::IssueLinkExternal>(params)?)
            }
            ProductMethod::ChangesRead => {
                ProductParams::ChangesRead(decode::<methods::ChangesRead>(params)?)
            }
            ProductMethod::ChangesFile => {
                ProductParams::ChangesFile(decode::<methods::ChangesFile>(params)?)
            }
            ProductMethod::ChangesGuideRead => {
                ProductParams::ChangesGuideRead(decode::<methods::ChangesGuideRead>(params)?)
            }
            ProductMethod::ChangesGuideSet => {
                ProductParams::ChangesGuideSet(decode::<methods::ChangesGuideSet>(params)?)
            }
            ProductMethod::IssueReadSource => {
                ProductParams::IssueReadSource(decode::<methods::IssueReadSource>(params)?)
            }
            ProductMethod::IssueSetSource => {
                ProductParams::IssueSetSource(decode::<methods::IssueSetSource>(params)?)
            }
            ProductMethod::IssueSync => {
                ProductParams::IssueSync(decode::<methods::IssueSync>(params)?)
            }
            ProductMethod::IssueReadGithub => {
                ProductParams::IssueReadGithub(decode::<methods::IssueReadGithub>(params)?)
            }
            ProductMethod::IssueFollow => {
                ProductParams::IssueFollow(decode::<methods::IssueFollow>(params)?)
            }
            ProductMethod::IssueChildren => {
                ProductParams::IssueChildren(decode::<methods::IssueChildren>(params)?)
            }
            ProductMethod::ShareGrant => {
                ProductParams::ShareGrant(decode::<methods::ShareGrant>(params)?)
            }
            ProductMethod::ShareRevoke => {
                ProductParams::ShareRevoke(decode::<methods::ShareRevoke>(params)?)
            }
            ProductMethod::ShareList => {
                ProductParams::ShareList(decode::<methods::ShareList>(params)?)
            }
            ProductMethod::ShareReceived => {
                ProductParams::ShareReceived(decode::<methods::ShareReceived>(params)?)
            }
            ProductMethod::ShareChats => {
                ProductParams::ShareChats(decode::<methods::ShareChats>(params)?)
            }
            ProductMethod::ShareCandidates => {
                ProductParams::ShareCandidates(decode::<methods::ShareCandidates>(params)?)
            }
            ProductMethod::OrgKeys => {
                decode::<methods::OrgKeys>(params)?;
                ProductParams::OrgKeys
            }
            ProductMethod::OrgAttestGateway => {
                ProductParams::OrgAttestGateway(decode::<methods::OrgAttestGateway>(params)?)
            }
            ProductMethod::OrgAttestSession => {
                ProductParams::OrgAttestSession(decode::<methods::OrgAttestSession>(params)?)
            }
            ProductMethod::ShareOffer => {
                ProductParams::ShareOffer(decode::<methods::ShareOffer>(params)?)
            }
            ProductMethod::ShareOfferRevoke => {
                ProductParams::ShareOfferRevoke(decode::<methods::ShareOfferRevoke>(params)?)
            }
            ProductMethod::ShareOffers => {
                ProductParams::ShareOffers(decode::<methods::ShareOffers>(params)?)
            }
            ProductMethod::OrgLink => ProductParams::OrgLink(decode::<methods::OrgLink>(params)?),
            ProductMethod::OrgGatewayProof => {
                ProductParams::OrgGatewayProof(decode::<methods::OrgGatewayProof>(params)?)
            }
            ProductMethod::OrgUnlink => {
                decode::<methods::OrgUnlink>(params)?;
                ProductParams::OrgUnlink
            }
            ProductMethod::EnterpriseStatus => {
                decode::<methods::EnterpriseStatus>(params)?;
                ProductParams::EnterpriseStatus
            }
            ProductMethod::EnterpriseLeave => {
                decode::<methods::EnterpriseLeave>(params)?;
                ProductParams::EnterpriseLeave
            }
            ProductMethod::EnterpriseInspectInvite => ProductParams::EnterpriseInspectInvite(
                decode::<methods::EnterpriseInspectInvite>(params)?,
            ),
            ProductMethod::EnterpriseJoin => {
                ProductParams::EnterpriseJoin(decode::<methods::EnterpriseJoin>(params)?)
            }
            ProductMethod::EnterpriseRepin => {
                ProductParams::EnterpriseRepin(decode::<methods::EnterpriseRepin>(params)?)
            }
            ProductMethod::EnterpriseInvites => {
                decode::<methods::EnterpriseInvites>(params)?;
                ProductParams::EnterpriseInvites
            }
            ProductMethod::EnterprisePrepareAdmin => ProductParams::EnterprisePrepareAdmin(
                decode::<methods::EnterprisePrepareAdmin>(params)?,
            ),
            ProductMethod::EnterpriseInvite => {
                ProductParams::EnterpriseInvite(decode::<methods::EnterpriseInvite>(params)?)
            }
            ProductMethod::EnterpriseWithdrawInvite => ProductParams::EnterpriseWithdrawInvite(
                decode::<methods::EnterpriseWithdrawInvite>(params)?,
            ),
            ProductMethod::EnterpriseRemoveOrg => {
                ProductParams::EnterpriseRemoveOrg(decode::<methods::EnterpriseRemoveOrg>(params)?)
            }
            ProductMethod::EnterpriseSetPolicy => {
                ProductParams::EnterpriseSetPolicy(decode::<methods::EnterpriseSetPolicy>(params)?)
            }
            ProductMethod::EnterpriseSetIdentity => {
                ProductParams::EnterpriseSetIdentity(decode::<methods::EnterpriseSetIdentity>(
                    params,
                )?)
            }
            ProductMethod::EnterpriseAdminsSet => {
                ProductParams::EnterpriseAdminsSet(decode::<methods::EnterpriseAdminsSet>(params)?)
            }
            ProductMethod::EnterprisePersonRename => ProductParams::EnterprisePersonRename(
                decode::<methods::EnterprisePersonRename>(params)?,
            ),
            ProductMethod::EnterprisePersonSuspend => ProductParams::EnterprisePersonSuspend(
                decode::<methods::EnterprisePersonSuspend>(params)?,
            ),
            ProductMethod::EnterprisePersonRemove => ProductParams::EnterprisePersonRemove(
                decode::<methods::EnterprisePersonRemove>(params)?,
            ),
            ProductMethod::EnterprisePersonRestore => ProductParams::EnterprisePersonRestore(
                decode::<methods::EnterprisePersonRestore>(params)?,
            ),
            ProductMethod::EnterprisePeople => {
                ProductParams::EnterprisePeople(decode::<methods::EnterprisePeople>(params)?)
            }
            ProductMethod::OrgPolicyGet => {
                decode::<methods::OrgPolicyGet>(params)?;
                ProductParams::OrgPolicyGet
            }
            ProductMethod::OrgPolicySet => {
                ProductParams::OrgPolicySet(decode::<methods::OrgPolicySet>(params)?)
            }
            ProductMethod::DirectorySearch => {
                ProductParams::DirectorySearch(decode::<methods::DirectorySearch>(params)?)
            }
            ProductMethod::DirectoryTeams => {
                ProductParams::DirectoryTeams(decode::<methods::DirectoryTeams>(params)?)
            }
            ProductMethod::OrgLinkStatus => {
                decode::<methods::OrgLinkStatus>(params)?;
                ProductParams::OrgLinkStatus
            }
            ProductMethod::GuestRefresh => {
                ProductParams::GuestRefresh(decode::<methods::GuestRefresh>(params)?)
            }
            ProductMethod::GuestKey => {
                decode::<methods::GuestKey>(params)?;
                ProductParams::GuestKey
            }
            ProductMethod::GuestDial => {
                ProductParams::GuestDial(decode::<methods::GuestDial>(params)?)
            }
            ProductMethod::GuestHangUp => {
                ProductParams::GuestHangUp(decode::<methods::GuestHangUp>(params)?)
            }
            ProductMethod::VisitorStatement => {
                ProductParams::VisitorStatement(decode::<methods::VisitorStatement>(params)?)
            }
            ProductMethod::BudgetList => {
                decode::<methods::BudgetList>(params)?;
                ProductParams::BudgetList
            }
            ProductMethod::BudgetSet => {
                ProductParams::BudgetSet(decode::<methods::BudgetSet>(params)?)
            }
            ProductMethod::BudgetRemove => {
                ProductParams::BudgetRemove(decode::<methods::BudgetRemove>(params)?)
            }
            ProductMethod::ModelUsageList => {
                ProductParams::ModelUsageList(decode::<methods::ModelUsageList>(params)?)
            }
            ProductMethod::UsageSummary => {
                ProductParams::UsageSummary(decode::<methods::UsageSummary>(params)?)
            }
            ProductMethod::ModelAccountGet => {
                ProductParams::ModelAccountGet(decode::<methods::ModelAccountGet>(params)?)
            }
            ProductMethod::ModelAccountSetKey => {
                ProductParams::ModelAccountSetKey(decode::<methods::ModelAccountSetKey>(params)?)
            }
            ProductMethod::ModelAccountClearKey => {
                ProductParams::ModelAccountClearKey(decode::<methods::ModelAccountClearKey>(
                    params,
                )?)
            }
            ProductMethod::ProfileList => {
                ProductParams::ProfileList(decode::<methods::ProfileList>(params)?)
            }
            ProductMethod::ProfileSave => {
                ProductParams::ProfileSave(decode::<methods::ProfileSave>(params)?)
            }
            ProductMethod::ProfileRemove => {
                ProductParams::ProfileRemove(decode::<methods::ProfileRemove>(params)?)
            }
            ProductMethod::ProfileAttachConnector => ProductParams::ProfileAttachConnector(
                decode::<methods::ProfileAttachConnector>(params)?,
            ),
            ProductMethod::ProfileDetachConnector => ProductParams::ProfileDetachConnector(
                decode::<methods::ProfileDetachConnector>(params)?,
            ),
            ProductMethod::ConnectorList => {
                ProductParams::ConnectorList(decode::<methods::ConnectorList>(params)?)
            }
            ProductMethod::ConnectorCreate => {
                ProductParams::ConnectorCreate(decode::<methods::ConnectorCreate>(params)?)
            }
            ProductMethod::ConnectorRemove => {
                ProductParams::ConnectorRemove(decode::<methods::ConnectorRemove>(params)?)
            }
            ProductMethod::ConversationSetProfile => ProductParams::ConversationSetProfile(
                decode::<methods::ConversationSetProfile>(params)?,
            ),
            ProductMethod::ConnectorAuthorize => {
                ProductParams::ConnectorAuthorize(decode::<methods::ConnectorAuthorize>(params)?)
            }
            ProductMethod::ConnectorRevoke => {
                ProductParams::ConnectorRevoke(decode::<methods::ConnectorRevoke>(params)?)
            }
            ProductMethod::GithubAppRead => {
                ProductParams::GithubAppRead(decode::<methods::GithubAppRead>(params)?)
            }
            ProductMethod::GithubAppRegister => {
                ProductParams::GithubAppRegister(decode::<methods::GithubAppRegister>(params)?)
            }
            ProductMethod::NessaCloudStatus => {
                decode::<methods::NessaCloudStatus>(params)?;
                ProductParams::NessaCloudStatus
            }
            ProductMethod::NessaCloudSignIn => {
                decode::<methods::NessaCloudSignIn>(params)?;
                ProductParams::NessaCloudSignIn
            }
            ProductMethod::NessaCloudCancelSignIn => {
                decode::<methods::NessaCloudCancelSignIn>(params)?;
                ProductParams::NessaCloudCancelSignIn
            }
            ProductMethod::NessaCloudDisconnect => {
                decode::<methods::NessaCloudDisconnect>(params)?;
                ProductParams::NessaCloudDisconnect
            }
            ProductMethod::NessaCloudHooksList => {
                decode::<methods::NessaCloudHooksList>(params)?;
                ProductParams::NessaCloudHooksList
            }
            ProductMethod::NessaCloudHooksCreate => {
                ProductParams::NessaCloudHooksCreate(decode::<methods::NessaCloudHooksCreate>(
                    params,
                )?)
            }
            ProductMethod::NessaCloudHooksSetSigningSecret => {
                ProductParams::NessaCloudHooksSetSigningSecret(decode::<
                    methods::NessaCloudHooksSetSigningSecret,
                >(params)?)
            }
            ProductMethod::NessaCloudHooksRevoke => {
                ProductParams::NessaCloudHooksRevoke(decode::<methods::NessaCloudHooksRevoke>(
                    params,
                )?)
            }
            ProductMethod::NessaCloudHooksDeadLetters => {
                decode::<methods::NessaCloudHooksDeadLetters>(params)?;
                ProductParams::NessaCloudHooksDeadLetters
            }
            ProductMethod::NessaCloudHooksDismissDeadLetter => {
                ProductParams::NessaCloudHooksDismissDeadLetter(decode::<
                    methods::NessaCloudHooksDismissDeadLetter,
                >(params)?)
            }
            ProductMethod::ArtifactCreate => {
                ProductParams::ArtifactCreate(decode::<methods::ArtifactCreate>(params)?)
            }
            ProductMethod::ArtifactRename => {
                ProductParams::ArtifactRename(decode::<methods::ArtifactRename>(params)?)
            }
            ProductMethod::ArtifactMove => {
                ProductParams::ArtifactMove(decode::<methods::ArtifactMove>(params)?)
            }
            ProductMethod::ArtifactDelete => {
                ProductParams::ArtifactDelete(decode::<methods::ArtifactDelete>(params)?)
            }
            ProductMethod::ArtifactChats => {
                ProductParams::ArtifactChats(decode::<methods::ArtifactChats>(params)?)
            }
            ProductMethod::ArtifactLink => {
                ProductParams::ArtifactLink(decode::<methods::ArtifactLink>(params)?)
            }
            ProductMethod::ArtifactUnlink => {
                ProductParams::ArtifactUnlink(decode::<methods::ArtifactUnlink>(params)?)
            }
            ProductMethod::ArtifactFollow => {
                ProductParams::ArtifactFollow(decode::<methods::ArtifactFollow>(params)?)
            }
            ProductMethod::FolderList => {
                ProductParams::FolderList(decode::<methods::FolderList>(params)?)
            }
            ProductMethod::FolderCreate => {
                ProductParams::FolderCreate(decode::<methods::FolderCreate>(params)?)
            }
            ProductMethod::FolderRename => {
                ProductParams::FolderRename(decode::<methods::FolderRename>(params)?)
            }
            ProductMethod::FolderMove => {
                ProductParams::FolderMove(decode::<methods::FolderMove>(params)?)
            }
            ProductMethod::FolderDelete => {
                ProductParams::FolderDelete(decode::<methods::FolderDelete>(params)?)
            }
            ProductMethod::DocJoin => ProductParams::DocJoin(decode::<methods::DocJoin>(params)?),
            ProductMethod::DocKeep => ProductParams::DocKeep(decode::<methods::DocKeep>(params)?),
            ProductMethod::DocPersonKey => {
                decode::<methods::DocPersonKey>(params)?;
                ProductParams::DocPersonKey
            }
            ProductMethod::DocPart => ProductParams::DocPart(decode::<methods::DocPart>(params)?),
            ProductMethod::DocChange => {
                ProductParams::DocChange(decode::<methods::DocChange>(params)?)
            }
            ProductMethod::DocPresence => {
                ProductParams::DocPresence(decode::<methods::DocPresence>(params)?)
            }
            ProductMethod::DocDone => ProductParams::DocDone(decode::<methods::DocDone>(params)?),
            ProductMethod::DocLeave => {
                ProductParams::DocLeave(decode::<methods::DocLeave>(params)?)
            }
            ProductMethod::PageList => {
                ProductParams::PageList(decode::<methods::PageList>(params)?)
            }
            ProductMethod::PageFind => {
                ProductParams::PageFind(decode::<methods::PageFind>(params)?)
            }
            ProductMethod::PageRead => {
                ProductParams::PageRead(decode::<methods::PageRead>(params)?)
            }
            ProductMethod::PageReleases => {
                ProductParams::PageReleases(decode::<methods::PageReleases>(params)?)
            }
            ProductMethod::PageSaves => {
                ProductParams::PageSaves(decode::<methods::PageSaves>(params)?)
            }
            ProductMethod::PageVisits => {
                ProductParams::PageVisits(decode::<methods::PageVisits>(params)?)
            }
            ProductMethod::PagePublish => {
                ProductParams::PagePublish(decode::<methods::PagePublish>(params)?)
            }
            ProductMethod::PageRestore => {
                ProductParams::PageRestore(decode::<methods::PageRestore>(params)?)
            }
            ProductMethod::PageRestoreSave => {
                ProductParams::PageRestoreSave(decode::<methods::PageRestoreSave>(params)?)
            }
            ProductMethod::PageSetAccess => {
                ProductParams::PageSetAccess(decode::<methods::PageSetAccess>(params)?)
            }
            ProductMethod::PageReplaceLink => {
                ProductParams::PageReplaceLink(decode::<methods::PageReplaceLink>(params)?)
            }
            ProductMethod::PageSetOptions => {
                ProductParams::PageSetOptions(decode::<methods::PageSetOptions>(params)?)
            }
            ProductMethod::PageSetLive => {
                ProductParams::PageSetLive(decode::<methods::PageSetLive>(params)?)
            }
            ProductMethod::PageSetServerUnlock => {
                ProductParams::PageSetServerUnlock(decode::<methods::PageSetServerUnlock>(params)?)
            }
            ProductMethod::PageTakeDown => {
                ProductParams::PageTakeDown(decode::<methods::PageTakeDown>(params)?)
            }
            ProductMethod::PageDelete => {
                ProductParams::PageDelete(decode::<methods::PageDelete>(params)?)
            }
            ProductMethod::PageInvite => {
                ProductParams::PageInvite(decode::<methods::PageInvite>(params)?)
            }
            ProductMethod::PageSetRole => {
                ProductParams::PageSetRole(decode::<methods::PageSetRole>(params)?)
            }
            ProductMethod::PageRemovePerson => {
                ProductParams::PageRemovePerson(decode::<methods::PageRemovePerson>(params)?)
            }
            ProductMethod::PagePublishDraft => {
                ProductParams::PagePublishDraft(decode::<methods::PagePublishDraft>(params)?)
            }
            ProductMethod::PageCloseDraft => {
                ProductParams::PageCloseDraft(decode::<methods::PageCloseDraft>(params)?)
            }
            ProductMethod::PagePeople => {
                ProductParams::PagePeople(decode::<methods::PagePeople>(params)?)
            }
            ProductMethod::PageCopy => {
                ProductParams::PageCopy(decode::<methods::PageCopy>(params)?)
            }
            ProductMethod::PageCheckOut => {
                ProductParams::PageCheckOut(decode::<methods::PageCheckOut>(params)?)
            }
            ProductMethod::PageStanding => {
                ProductParams::PageStanding(decode::<methods::PageStanding>(params)?)
            }
            ProductMethod::CopiesStatus => {
                decode::<methods::CopiesStatus>(params)?;
                ProductParams::CopiesStatus
            }
            ProductMethod::CopiesSet => {
                ProductParams::CopiesSet(decode::<methods::CopiesSet>(params)?)
            }
            ProductMethod::CopiesSetArtifact => {
                ProductParams::CopiesSetArtifact(decode::<methods::CopiesSetArtifact>(params)?)
            }
            ProductMethod::CopiesComputers => {
                ProductParams::CopiesComputers(decode::<methods::CopiesComputers>(params)?)
            }
            ProductMethod::CopiesList => {
                ProductParams::CopiesList(decode::<methods::CopiesList>(params)?)
            }
            ProductMethod::CopiesFind => {
                ProductParams::CopiesFind(decode::<methods::CopiesFind>(params)?)
            }
            ProductMethod::CopiesRead => {
                ProductParams::CopiesRead(decode::<methods::CopiesRead>(params)?)
            }
            ProductMethod::AccountKeyStatus => {
                decode::<methods::AccountKeyStatus>(params)?;
                ProductParams::AccountKeyStatus
            }
            ProductMethod::AccountKeyCreate => {
                ProductParams::AccountKeyCreate(decode::<methods::AccountKeyCreate>(params)?)
            }
            ProductMethod::AccountKeyRequestApproval => {
                ProductParams::AccountKeyRequestApproval(decode::<
                    methods::AccountKeyRequestApproval,
                >(params)?)
            }
            ProductMethod::AccountKeyConfirmRequest => ProductParams::AccountKeyConfirmRequest(
                decode::<methods::AccountKeyConfirmRequest>(params)?,
            ),
            ProductMethod::AccountKeyCancelRequest => ProductParams::AccountKeyCancelRequest(
                decode::<methods::AccountKeyCancelRequest>(params)?,
            ),
            ProductMethod::AccountKeyApprovals => {
                ProductParams::AccountKeyApprovals(decode::<methods::AccountKeyApprovals>(params)?)
            }
            ProductMethod::AccountKeyApprove => {
                ProductParams::AccountKeyApprove(decode::<methods::AccountKeyApprove>(params)?)
            }
            ProductMethod::AccountKeyDeny => {
                ProductParams::AccountKeyDeny(decode::<methods::AccountKeyDeny>(params)?)
            }
            ProductMethod::AccountKeyRecover => {
                ProductParams::AccountKeyRecover(decode::<methods::AccountKeyRecover>(params)?)
            }
            ProductMethod::AccountKeyDevices => {
                ProductParams::AccountKeyDevices(decode::<methods::AccountKeyDevices>(params)?)
            }
            ProductMethod::AccountKeyRemoveDevice => ProductParams::AccountKeyRemoveDevice(
                decode::<methods::AccountKeyRemoveDevice>(params)?,
            ),
            ProductMethod::AccountKeyReplaceCode => {
                ProductParams::AccountKeyReplaceCode(decode::<methods::AccountKeyReplaceCode>(
                    params,
                )?)
            }
            ProductMethod::AccountKeyAcceptReplaced => ProductParams::AccountKeyAcceptReplaced(
                decode::<methods::AccountKeyAcceptReplaced>(params)?,
            ),
            ProductMethod::AccountKeySetServerAccess => {
                ProductParams::AccountKeySetServerAccess(decode::<
                    methods::AccountKeySetServerAccess,
                >(params)?)
            }
            ProductMethod::AccountKeyUnlocks => {
                ProductParams::AccountKeyUnlocks(decode::<methods::AccountKeyUnlocks>(params)?)
            }
            ProductMethod::NessaCloudUsage => {
                decode::<methods::NessaCloudUsage>(params)?;
                ProductParams::NessaCloudUsage
            }
            ProductMethod::ComputeAccounts => {
                decode::<methods::ComputeAccounts>(params)?;
                ProductParams::ComputeAccounts
            }
            ProductMethod::ComputeConnect => {
                ProductParams::ComputeConnect(decode::<methods::ComputeConnect>(params)?)
            }
            ProductMethod::ComputeDisconnect => {
                ProductParams::ComputeDisconnect(decode::<methods::ComputeDisconnect>(params)?)
            }
            ProductMethod::ComputePrices => {
                decode::<methods::ComputePrices>(params)?;
                ProductParams::ComputePrices
            }
            ProductMethod::ComputeOffers => {
                ProductParams::ComputeOffers(decode::<methods::ComputeOffers>(params)?)
            }
            ProductMethod::ComputeGroups => {
                ProductParams::ComputeGroups(decode::<methods::ComputeGroups>(params)?)
            }
            ProductMethod::ComputeGroup => {
                ProductParams::ComputeGroup(decode::<methods::ComputeGroup>(params)?)
            }
            ProductMethod::ComputeStart => {
                ProductParams::ComputeStart(decode::<methods::ComputeStart>(params)?)
            }
            ProductMethod::ComputeStop => {
                ProductParams::ComputeStop(decode::<methods::ComputeStop>(params)?)
            }
            ProductMethod::ComputeAddresses => {
                ProductParams::ComputeAddresses(decode::<methods::ComputeAddresses>(params)?)
            }
            ProductMethod::ComputeRun => {
                ProductParams::ComputeRun(decode::<methods::ComputeRun>(params)?)
            }
            ProductMethod::ComputeStartJob => {
                ProductParams::ComputeStartJob(decode::<methods::ComputeStartJob>(params)?)
            }
            ProductMethod::ComputeReadJob => {
                ProductParams::ComputeReadJob(decode::<methods::ComputeReadJob>(params)?)
            }
            ProductMethod::ComputeStopJob => {
                ProductParams::ComputeStopJob(decode::<methods::ComputeStopJob>(params)?)
            }
        })
    }
}

fn decode<M: Method>(params: Value) -> Result<M::Params, ParamsRefused> {
    serde_json::from_value(params).map_err(|_| ParamsRefused)
}

/// Params that do not decode into their method's declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamsRefused;

/// A method's params, decoded into the type the manifest declares for it.
pub enum ProductParams {
    SessionAuthenticate(SessionAuthenticateParams),
    AuthSession,
    SessionRefresh(SessionRefreshParams),
    ServerHealth,
    ServerReach,
    ProvidersCloseIssue(ProviderCloseParams),
    ProvidersProbe(ProviderProbeParams),
    ServerActivity,
    ServerDrain,
    ServerReopen,
    CredentialIssue(CredentialIssueParams),
    CredentialIssueWindow(CredentialIssueWindowParams),
    CredentialList(CredentialListParams),
    CredentialRevoke(CredentialRevokeParams),
    GroupList,
    GroupMembers(GroupMembersParams),
    GroupCreate(GroupCreateParams),
    PersonRename(PersonRenameParams),
    PersonMembership,
    PersonInvite(PersonInviteParams),
    PersonInvites(PersonInvitesParams),
    PersonWithdrawInvite(PersonWithdrawInviteParams),
    PersonRemove(PersonRemoveParams),
    PersonRestore(PersonRestoreParams),
    PersonSetRole(PersonSetRoleParams),
    GroupRename(GroupRenameParams),
    GroupMove(GroupMoveParams),
    GroupDelete(GroupDeleteParams),
    GroupAddMember(GroupMemberParams),
    GroupRemoveMember(GroupMemberParams),
    BrowserLoginCode,
    ConversationCreate(ConversationCreateParams),
    ConversationRead(ConversationReadParams),
    ConversationRecordsHead(ConversationRecordsHeadParams),
    ConversationRecordsPage(ConversationRecordsPageParams),
    ConversationList(ConversationListParams),
    ConversationObserve(ConversationObserveParams),
    ConversationSend(ConversationSendParams),
    ConversationSteer(ConversationSendParams),
    ConversationRemove(ConversationRemoveParams),
    ConversationStop(ConversationStopParams),
    ConversationReceipt(ConversationReceiptParams),
    ConversationMessage(ConversationMessageParams),
    ConversationMessageStatus(ConversationMessageStatusParams),
    ConversationAnswer(ConversationAnswerParams),
    ConversationPermissionReview(ConversationPermissionReviewParams),
    ConversationQuestionReview(ConversationQuestionReviewParams),
    ConversationAnswerQuestion(ConversationAnswerQuestionParams),
    ConversationCancel(ConversationCancelParams),
    ConversationClose(ConversationCloseParams),
    ConversationArchive(ConversationArchiveParams),
    ConversationUnarchive(ConversationArchiveParams),
    ConversationRename(ConversationRenameParams),
    ConversationDecisions(ConversationDecisionsParams),
    ConversationPauseAutoPick(ConversationPauseAutoPickParams),
    DecisionExplain(DecisionExplainParams),
    DecisionLog(DecisionLogParams),
    DecisionOverview(DecisionOverviewParams),
    DecisionHelperSettings(DecisionHelperSettingsParams),
    DecisionSetHelper(DecisionSetHelperParams),
    DecisionHelperQueue(DecisionHelperQueueParams),
    DecisionShowAnyway(DecisionShowAnywayParams),
    DecisionForgetNote(DecisionForgetNoteParams),
    ProjectRules(ProjectRulesParams),
    RuleChange(RuleChangeParams),
    ConversationDelete(ConversationDeleteParams),
    ConversationReorder(ConversationReorderParams),
    ArtifactRead(ArtifactReadParams),
    ArtifactGet(ArtifactGetParams),
    ArtifactVersions(ArtifactVersionsParams),
    ArtifactLibrary(ArtifactLibraryParams),
    ArtifactOpened(ArtifactOpenedParams),
    ArtifactRevise(ArtifactReviseParams),
    ArtifactSave(ArtifactSaveParams),
    TabOpen(TabOpenParams),
    RecordList(AppRecordListParams),
    RecordRead(AppRecordReadParams),
    RecordWrite(AppRecordWriteParams),
    RecordDelete(AppRecordDeleteParams),
    ReferenceOpen(ReferenceOpenParams),
    ArtifactComments(ArtifactCommentsParams),
    ArtifactReplies(ArtifactRepliesParams),
    ArtifactComment(ArtifactCommentParams),
    ArtifactReply(ArtifactReplyParams),
    ArtifactResolve(ArtifactResolveParams),
    AttachmentBegin(AttachmentBeginParams),
    AttachmentWrite(AttachmentWriteParams),
    AgentAccountList,
    AgentAccountAdd(AgentAccountAddParams),
    AgentAccountRename(AgentAccountRenameParams),
    AgentAccountSetDefault(AgentAccountSetDefaultParams),
    AgentAccountSetKey(AgentAccountSetKeyParams),
    AgentAccountRemove(AgentAccountRemoveParams),
    AgentAccountSignInCommand(AgentAccountSignInCommandParams),
    AgentsList,
    AgentsDescribe,
    AgentsApplyLaunchSources(AgentsApplyLaunchSourcesParams),
    AgentsSetLaunchSource(AgentsSetLaunchSourceParams),
    AgentsSetNativeHooks(AgentsSetNativeHooksParams),
    AgentsFollow(AgentsFollowParams),
    FollowsStop(FollowsStopParams),
    AgentsRuntimeStatus,
    AgentsRecheckRuntimes(AgentsRecheckRuntimesParams),
    AgentsSetExecutablePath(AgentsSetExecutablePathParams),
    AgentsSetEnabled(AgentsSetEnabledParams),
    ConversationSetApprovalMode(ConversationSetApprovalModeParams),
    ConversationSetUsageLimitAutoContinue(ConversationSetUsageLimitAutoContinueParams),
    ConversationCatalogueHead(ConversationCatalogueHeadParams),
    ConversationCatalogueManifest(ConversationCatalogueManifestParams),
    ConversationCatalogueResolve(ConversationCatalogueResolveParams),
    McpCallTool(McpCallToolParams),
    McpReadResource(McpReadResourceParams),
    McpReleaseApp(McpReleaseAppParams),
    McpSendMessage(McpSendMessageParams),
    McpUpdateModelContext(McpUpdateModelContextParams),
    McpServersList,
    McpServersSave(McpServersSaveParams),
    McpServersRemove(McpServersRemoveParams),
    McpServersInspect(McpServersInspectParams),
    McpServersAuthorize(McpServersAuthorizeParams),
    McpServersRevoke(McpServersRevokeParams),
    AppsTrusted,
    AppsUntrust(AppsUntrustParams),
    AppsStarter(AppsStarterParams),
    AppsReview(AppsReviewParams),
    AppsInstall(AppsInstallParams),
    AppsUpdate(AppsUpdateParams),
    AppsInstalled,
    AppsRead(AppsReadParams),
    AppsCatalogue,
    AppsCatalogueRead(AppsCatalogueReadParams),
    AppsUninstall(AppsUninstallParams),
    AppsApproveVersion(AppsApproveVersionParams),
    AppsBlockSource(AppsBlockSourceParams),
    AppsSetMounted(AppsSetMountedParams),
    AppsPermissions(AppsPermissionsParams),
    AppsSetPermission(AppsSetPermissionParams),
    AppsIssueCredential(AppsIssueCredentialParams),
    AppsRevokeCredentials(AppsRevokeCredentialsParams),
    AppsStop(AppsStopParams),
    AppsTransferBegin(AppsTransferBeginParams),
    AppsTransferWrite(AppsTransferWriteParams),
    AppsTransferRead(AppsTransferReadParams),
    PhoneEndpoint(PhoneEndpointParams),
    PhoneAuthorize(PhoneAuthorizeParams),
    PhoneStatus(PhoneStatusParams),
    PairingCreate(PairingCreateParams),
    PairingPending,
    PairingStatus(PairingInvitationParams),
    PairingApprove(PairingApproveParams),
    PairingDeny(PairingInvitationParams),
    PairingCancel(PairingInvitationParams),
    PairingSetLinking(PairingSetLinkingParams),
    PairingSetTunnel(PairingSetTunnelParams),
    PairingTunnel,
    GithubLiveEvents(GithubLiveEventsParams),
    GithubStatus,
    GithubConnect,
    DevicesList,
    GithubCancel,
    GithubDisconnect,
    GithubRepositories,
    GithubFeed(GithubFeedParams),
    GithubComments(GithubCommentsParams),
    GithubAddComment(GithubAddCommentParams),
    GithubReactComment(GithubReactCommentParams),
    GithubUnreactComment(GithubUnreactCommentParams),
    PeerEnroll(PeerEnrollParams),
    PeerList,
    PeerForget(PeerForgetParams),
    PeerRelay(PeerRelayParams),
    PeerFollow(PeerFollowParams),
    RemoteList,
    RemoteAdd(RemoteAddParams),
    RemoteRemove(RemoteIdParams),
    RemoteCredential(RemoteIdParams),
    GrantsSubscribe(GrantsSubscribeParams),
    GrantsPage(GrantsPageParams),
    GrantsUnsubscribe(GrantsUnsubscribeParams),
    ConversationSubscribe(ConversationSubscribeParams),
    ConversationSubscribeList(ConversationSubscribeListParams),
    ConversationUnsubscribe(ConversationUnsubscribeParams),
    ConversationShare(ConversationShareParams),
    ConversationUnshare(ConversationUnshareParams),
    ConversationShares(ConversationSharesParams),
    DirectoryShare(DirectoryShareParams),
    DirectoryRevoke(DirectoryRevokeParams),
    DirectoryGrants(DirectoryGrantsParams),
    ConversationPermissionRules(ConversationPermissionRulesParams),
    ConversationRevokePermissionRule(ConversationRevokePermissionRuleParams),
    WorkspacePublish(WorkspacePublishParams),
    WorkspaceAnswer(WorkspaceAnswerParams),
    WorkspaceRead,
    WorkspaceArrange(WorkspaceArrangeParams),
    WorkspaceClosePane(WorkspaceClosePaneParams),
    ChannelCreate(ChannelCreateParams),
    OwnerTransfer(OwnerTransferParams),
    OwnerChoices,
    OwnerPeople(OwnerPeopleParams),
    ChannelList(ChannelListParams),
    ChannelSetCoordinator(ChannelSetCoordinatorParams),
    ChannelSetDefaults(ChannelSetDefaultsParams),
    ChannelSetHome(ChannelSetHomeParams),
    ChannelFolderPack(ChannelFolderPackParams),
    ChannelFolderRead(ChannelFolderReadParams),
    ChannelIcon(ChannelIconParams),
    ChannelFolderSeed(ChannelFolderSeedParams),
    ReplyStyleRead(ReplyStyleReadParams),
    ReplyStyleSet(ReplyStyleSetParams),
    ConversationSubscribeEvents(ConversationSubscribeEventsParams),
    ConversationReadEarlier(ConversationReadEarlierParams),
    ConversationWhoami(ConversationWhoamiParams),
    ConversationReadTranscript(ConversationReadTranscriptParams),
    ConversationSearchTranscript(ConversationSearchTranscriptParams),
    ConversationReadAttachment(ConversationReadAttachmentParams),
    ConversationPeek(ConversationReadParams),
    ConversationSetModel(ConversationSetModelParams),
    ConversationSwitchAgent(ConversationSwitchAgentParams),
    ConversationStartFresh(ConversationStartFreshParams),
    ConversationFork(ConversationForkParams),
    VaultStatus,
    VaultSetup(VaultPassphraseParams),
    VaultUnlock(VaultPassphraseParams),
    VaultChangePassphrase(VaultPassphraseParams),
    VaultMakeRecoveryCode,
    VaultConfirmRecoveryCode(VaultRecoveryCodeParams),
    VaultUnlockWithRecoveryCode(VaultRecoveryCodeParams),
    VaultLock,
    BoatStatus,
    BoatSave(BoatSaveParams),
    BoatSignIn,
    BoatCancelSignIn,
    BoatDisconnect,
    Agent37Status,
    Agent37Save(Agent37SaveParams),
    Agent37Disconnect,
    CloudRead,
    CloudChoose(CloudChooseParams),
    PreviewOpen(PreviewOpenParams),
    CloudAwsProfiles,
    CloudAwsBegin(AwsSetupBeginParams),
    CloudAwsRead,
    CloudAwsPlan(AwsSetupPlanParams),
    CloudAwsBack(AwsSetupPressParams),
    CloudAwsApprove(AwsSetupPressParams),
    CloudAwsRemove(AwsSetupPressParams),
    CloudAwsAgain(AwsSetupPressParams),
    CloudAwsClose(AwsSetupCloseParams),
    CloudAwsGateway(AwsSetupGatewayParams),
    CloudBoxesList,
    CloudBoxesCreate(CloudBoxCreateParams),
    CloudBoxesEnsure(CloudBoxEnsureParams),
    CloudBoxesWake(CloudBoxIdParams),
    CloudBoxesSleep(CloudBoxIdParams),
    CloudBoxesRename(CloudBoxRenameParams),
    CloudBoxesDelete(CloudBoxIdParams),
    ConversationWebhookCursor(ConversationWebhookCursorParams),
    ConversationWebhookReset(ConversationWebhookResetParams),
    ConversationResetSandbox(ConversationResetSandboxParams),
    VoiceStatus,
    VoiceSaveKey(VoiceSaveKeyParams),
    VoiceForgetKey,
    VoiceStartCall(VoiceStartCallParams),
    VoiceRead(VoiceReadParams),
    VoiceRenewCall(VoiceCallLeaseParams),
    VoiceEndCall(VoiceCallLeaseParams),
    TerminalOpen(TerminalOpenParams),
    TerminalList,
    TerminalAttach(TerminalViewParams),
    TerminalFocus(TerminalViewParams),
    TerminalFit(TerminalViewParams),
    TerminalDetach(TerminalDetachParams),
    TerminalInput(TerminalInputParams),
    TerminalHistory(TerminalHistoryParams),
    TerminalRead(TerminalReadParams),
    TerminalClose(TerminalCloseParams),
    TerminalRename(TerminalRenameParams),
    TerminalResumeSettings,
    TerminalSetResumeSettings(TerminalResumeSettings),
    TerminalForgetSaved(TerminalForgetSavedParams),
    IssueCreate(IssueCreateParams),
    IssueList(IssueListParams),
    IssueRead(IssueReadParams),
    IssueSlot(IssueSlotParams),
    IssueSlotCall(IssueSlotCallParams),
    IssueSlotClose(IssueSlotCloseParams),
    IssueReadText(IssueReadTextParams),
    IssueUpdate(IssueUpdateParams),
    IssueSetStatus(IssueSetStatusParams),
    IssueHandOff(IssueHandOffParams),
    IssueSetHelper(IssueSetHelperParams),
    IssueComment(IssueCommentParams),
    IssueLinkExternal(IssueLinkExternalParams),
    ChangesRead(ChangesReadParams),
    ChangesFile(ChangesFileParams),
    ChangesGuideRead(ChangesGuideReadParams),
    ChangesGuideSet(ChangesGuideSetParams),
    IssueReadSource(IssueReadSourceParams),
    IssueSetSource(IssueSetSourceParams),
    IssueSync(IssueSyncParams),
    IssueReadGithub(IssueReadGithubParams),
    IssueFollow(IssueFollowParams),
    IssueChildren(IssueChildrenParams),
    ShareGrant(ShareGrantParams),
    ShareRevoke(ShareRevokeParams),
    ShareList(ShareListParams),
    ShareReceived(ShareReceivedParams),
    ShareChats(ShareChatsParams),
    ShareCandidates(ShareCandidatesParams),
    OrgKeys,
    OrgAttestGateway(OrgAttestGatewayParams),
    OrgAttestSession(OrgAttestSessionParams),
    ShareOffer(ShareOfferParams),
    ShareOfferRevoke(ShareOfferRevokeParams),
    ShareOffers(ShareOffersParams),
    OrgLink(OrgLinkParams),
    OrgGatewayProof(OrgGatewayProofParams),
    OrgUnlink,
    EnterpriseStatus,
    EnterpriseLeave,
    EnterpriseInspectInvite(EnterpriseTokenParams),
    EnterpriseJoin(EnterpriseTokenParams),
    EnterpriseRepin(EnterpriseTokenParams),
    EnterpriseInvites,
    EnterprisePrepareAdmin(EnterprisePrepareAdminParams),
    EnterpriseInvite(EnterpriseInviteParams),
    EnterpriseWithdrawInvite(EnterpriseWithdrawInviteParams),
    EnterpriseRemoveOrg(EnterpriseRemoveOrgParams),
    EnterpriseSetPolicy(EnterpriseSetPolicyParams),
    EnterpriseSetIdentity(EnterpriseSetIdentityParams),
    EnterpriseAdminsSet(EnterpriseAdminsSetParams),
    EnterprisePersonRename(EnterprisePersonRenameParams),
    EnterprisePersonSuspend(EnterprisePersonStandingParams),
    EnterprisePersonRemove(EnterprisePersonStandingParams),
    EnterprisePersonRestore(EnterprisePersonStandingParams),
    EnterprisePeople(EnterprisePeopleParams),
    OrgPolicyGet,
    OrgPolicySet(OrgPolicySetParams),
    DirectorySearch(DirectorySearchParams),
    DirectoryTeams(DirectoryTeamsParams),
    OrgLinkStatus,
    GuestRefresh(GuestRefreshParams),
    GuestKey,
    GuestDial(GuestDialParams),
    GuestHangUp(GuestHangUpParams),
    VisitorStatement(VisitorStatementParams),
    BudgetList,
    BudgetSet(BudgetSetParams),
    BudgetRemove(BudgetRemoveParams),
    ModelUsageList(ModelUsageListParams),
    UsageSummary(UsageSummaryParams),
    ModelAccountGet(ModelAccountParams),
    ModelAccountSetKey(ModelAccountSetKeyParams),
    ModelAccountClearKey(ModelAccountClearKeyParams),
    ProfileList(ProfileListParams),
    ProfileSave(ProfileSaveParams),
    ProfileRemove(ProfileRemoveParams),
    ProfileAttachConnector(ProfileConnectorParams),
    ProfileDetachConnector(ProfileConnectorParams),
    ConnectorList(ConnectorListParams),
    ConnectorCreate(ConnectorCreateParams),
    ConnectorRemove(ConnectorRefParams),
    ConversationSetProfile(ConversationSetProfileParams),
    ConnectorAuthorize(ConnectorRefParams),
    ConnectorRevoke(ConnectorRefParams),
    GithubAppRead(GithubAppReadParams),
    GithubAppRegister(GithubAppRegisterParams),
    NessaCloudStatus,
    NessaCloudSignIn,
    NessaCloudCancelSignIn,
    NessaCloudDisconnect,
    NessaCloudHooksList,
    NessaCloudHooksCreate(NessaCloudHookCreateParams),
    NessaCloudHooksSetSigningSecret(NessaCloudHookSetSigningSecretParams),
    NessaCloudHooksRevoke(NessaCloudHookRevokeParams),
    NessaCloudHooksDeadLetters,
    NessaCloudHooksDismissDeadLetter(NessaCloudDismissDeadLetterParams),
    ArtifactCreate(ArtifactCreateParams),
    ArtifactRename(ArtifactRenameParams),
    ArtifactMove(ArtifactMoveParams),
    ArtifactDelete(ArtifactDeleteParams),
    ArtifactChats(ArtifactChatsParams),
    ArtifactLink(ArtifactLinkParams),
    ArtifactUnlink(ArtifactLinkParams),
    ArtifactFollow(ArtifactFollowParams),
    FolderList(FolderListParams),
    FolderCreate(FolderCreateParams),
    FolderRename(FolderRenameParams),
    FolderMove(FolderMoveParams),
    FolderDelete(FolderDeleteParams),
    DocJoin(DocJoinParams),
    DocKeep(DocKeepParams),
    DocPersonKey,
    DocPart(DocPartParams),
    DocChange(DocChangeParams),
    DocPresence(DocPresenceParams),
    DocDone(DocDoneParams),
    DocLeave(DocLeaveParams),
    PageList(PageListParams),
    PageFind(PageFindParams),
    PageRead(PageReadParams),
    PageReleases(PageReleasesParams),
    PageSaves(PageSavesParams),
    PageVisits(PageVisitsParams),
    PagePublish(PagePublishParams),
    PageRestore(PageRestoreParams),
    PageRestoreSave(PageRestoreSaveParams),
    PageSetAccess(PageSetAccessParams),
    PageReplaceLink(PageReplaceLinkParams),
    PageSetOptions(PageSetOptionsParams),
    PageSetLive(PageSetLiveParams),
    PageSetServerUnlock(PageSetServerUnlockParams),
    PageTakeDown(PageTakeDownParams),
    PageDelete(PageDeleteParams),
    PageInvite(PageInviteParams),
    PageSetRole(PageSetRoleParams),
    PageRemovePerson(PageRemovePersonParams),
    PagePublishDraft(PagePublishDraftParams),
    PageCloseDraft(PageCloseDraftParams),
    PagePeople(PagePeopleParams),
    PageCopy(PageCopyParams),
    PageCheckOut(PageCheckOutParams),
    PageStanding(PageStandingParams),
    CopiesStatus,
    CopiesSet(CopiesSetParams),
    CopiesSetArtifact(CopiesSetArtifactParams),
    CopiesComputers(CopiesComputersParams),
    CopiesList(CopiesListParams),
    CopiesFind(CopiesFindParams),
    CopiesRead(CopiesReadParams),
    AccountKeyStatus,
    AccountKeyCreate(AccountKeyRequestParams),
    AccountKeyRequestApproval(AccountKeyRequestParams),
    AccountKeyConfirmRequest(AccountKeyConfirmParams),
    AccountKeyCancelRequest(AccountKeyRequestParams),
    AccountKeyApprovals(AccountKeyApprovalsParams),
    AccountKeyApprove(AccountKeyApproveParams),
    AccountKeyDeny(AccountKeyDenyParams),
    AccountKeyRecover(AccountKeyRecoverParams),
    AccountKeyDevices(AccountKeyDevicesParams),
    AccountKeyRemoveDevice(AccountKeyRemoveDeviceParams),
    AccountKeyReplaceCode(AccountKeyReplaceCodeParams),
    AccountKeyAcceptReplaced(AccountKeyAcceptReplacedParams),
    AccountKeySetServerAccess(AccountKeySetServerAccessParams),
    AccountKeyUnlocks(AccountKeyUnlocksParams),
    NessaCloudUsage,
    ComputeAccounts,
    ComputeConnect(ComputeConnectParams),
    ComputeDisconnect(ComputeDisconnectParams),
    ComputePrices,
    ComputeOffers(ComputeCloudParams),
    ComputeGroups(ComputeCloudParams),
    ComputeGroup(ComputeGroupParams),
    ComputeStart(ComputeStartParams),
    ComputeStop(ComputeGroupParams),
    ComputeAddresses(ComputeGroupParams),
    ComputeRun(ComputeRunParams),
    ComputeStartJob(ComputeStartJobParams),
    ComputeReadJob(ComputeReadJobParams),
    ComputeStopJob(ComputeJobParams),
}

impl ProductParams {
    /// The method these params belong to.
    pub const fn method(&self) -> ProductMethod {
        match self {
            ProductParams::SessionAuthenticate(_) => ProductMethod::SessionAuthenticate,
            ProductParams::AuthSession => ProductMethod::AuthSession,
            ProductParams::SessionRefresh(_) => ProductMethod::SessionRefresh,
            ProductParams::ServerHealth => ProductMethod::ServerHealth,
            ProductParams::ServerReach => ProductMethod::ServerReach,
            ProductParams::ProvidersCloseIssue(_) => ProductMethod::ProvidersCloseIssue,
            ProductParams::ProvidersProbe(_) => ProductMethod::ProvidersProbe,
            ProductParams::ServerActivity => ProductMethod::ServerActivity,
            ProductParams::ServerDrain => ProductMethod::ServerDrain,
            ProductParams::ServerReopen => ProductMethod::ServerReopen,
            ProductParams::CredentialIssue(_) => ProductMethod::CredentialIssue,
            ProductParams::CredentialIssueWindow(_) => ProductMethod::CredentialIssueWindow,
            ProductParams::CredentialList(_) => ProductMethod::CredentialList,
            ProductParams::CredentialRevoke(_) => ProductMethod::CredentialRevoke,
            ProductParams::GroupList => ProductMethod::GroupList,
            ProductParams::GroupMembers(_) => ProductMethod::GroupMembers,
            ProductParams::GroupCreate(_) => ProductMethod::GroupCreate,
            ProductParams::PersonRename(_) => ProductMethod::PersonRename,
            ProductParams::PersonMembership => ProductMethod::PersonMembership,
            ProductParams::PersonInvite(_) => ProductMethod::PersonInvite,
            ProductParams::PersonInvites(_) => ProductMethod::PersonInvites,
            ProductParams::PersonWithdrawInvite(_) => ProductMethod::PersonWithdrawInvite,
            ProductParams::PersonRemove(_) => ProductMethod::PersonRemove,
            ProductParams::PersonRestore(_) => ProductMethod::PersonRestore,
            ProductParams::PersonSetRole(_) => ProductMethod::PersonSetRole,
            ProductParams::GroupRename(_) => ProductMethod::GroupRename,
            ProductParams::GroupMove(_) => ProductMethod::GroupMove,
            ProductParams::GroupDelete(_) => ProductMethod::GroupDelete,
            ProductParams::GroupAddMember(_) => ProductMethod::GroupAddMember,
            ProductParams::GroupRemoveMember(_) => ProductMethod::GroupRemoveMember,
            ProductParams::BrowserLoginCode => ProductMethod::BrowserLoginCode,
            ProductParams::ConversationCreate(_) => ProductMethod::ConversationCreate,
            ProductParams::ConversationRead(_) => ProductMethod::ConversationRead,
            ProductParams::ConversationRecordsHead(_) => ProductMethod::ConversationRecordsHead,
            ProductParams::ConversationRecordsPage(_) => ProductMethod::ConversationRecordsPage,
            ProductParams::ConversationList(_) => ProductMethod::ConversationList,
            ProductParams::ConversationObserve(_) => ProductMethod::ConversationObserve,
            ProductParams::ConversationSend(_) => ProductMethod::ConversationSend,
            ProductParams::ConversationSteer(_) => ProductMethod::ConversationSteer,
            ProductParams::ConversationRemove(_) => ProductMethod::ConversationRemove,
            ProductParams::ConversationStop(_) => ProductMethod::ConversationStop,
            ProductParams::ConversationReceipt(_) => ProductMethod::ConversationReceipt,
            ProductParams::ConversationMessage(_) => ProductMethod::ConversationMessage,
            ProductParams::ConversationMessageStatus(_) => ProductMethod::ConversationMessageStatus,
            ProductParams::ConversationAnswer(_) => ProductMethod::ConversationAnswer,
            ProductParams::ConversationPermissionReview(_) => {
                ProductMethod::ConversationPermissionReview
            }
            ProductParams::ConversationQuestionReview(_) => {
                ProductMethod::ConversationQuestionReview
            }
            ProductParams::ConversationAnswerQuestion(_) => {
                ProductMethod::ConversationAnswerQuestion
            }
            ProductParams::ConversationCancel(_) => ProductMethod::ConversationCancel,
            ProductParams::ConversationClose(_) => ProductMethod::ConversationClose,
            ProductParams::ConversationArchive(_) => ProductMethod::ConversationArchive,
            ProductParams::ConversationUnarchive(_) => ProductMethod::ConversationUnarchive,
            ProductParams::ConversationRename(_) => ProductMethod::ConversationRename,
            ProductParams::ConversationDecisions(_) => ProductMethod::ConversationDecisions,
            ProductParams::ConversationPauseAutoPick(_) => ProductMethod::ConversationPauseAutoPick,
            ProductParams::DecisionExplain(_) => ProductMethod::DecisionExplain,
            ProductParams::DecisionLog(_) => ProductMethod::DecisionLog,
            ProductParams::DecisionOverview(_) => ProductMethod::DecisionOverview,
            ProductParams::DecisionHelperSettings(_) => ProductMethod::DecisionHelperSettings,
            ProductParams::DecisionSetHelper(_) => ProductMethod::DecisionSetHelper,
            ProductParams::DecisionHelperQueue(_) => ProductMethod::DecisionHelperQueue,
            ProductParams::DecisionShowAnyway(_) => ProductMethod::DecisionShowAnyway,
            ProductParams::DecisionForgetNote(_) => ProductMethod::DecisionForgetNote,
            ProductParams::ProjectRules(_) => ProductMethod::ProjectRules,
            ProductParams::RuleChange(_) => ProductMethod::RuleChange,
            ProductParams::ConversationDelete(_) => ProductMethod::ConversationDelete,
            ProductParams::ConversationReorder(_) => ProductMethod::ConversationReorder,
            ProductParams::ArtifactRead(_) => ProductMethod::ArtifactRead,
            ProductParams::ArtifactGet(_) => ProductMethod::ArtifactGet,
            ProductParams::ArtifactVersions(_) => ProductMethod::ArtifactVersions,
            ProductParams::ArtifactLibrary(_) => ProductMethod::ArtifactLibrary,
            ProductParams::ArtifactOpened(_) => ProductMethod::ArtifactOpened,
            ProductParams::ArtifactRevise(_) => ProductMethod::ArtifactRevise,
            ProductParams::ArtifactSave(_) => ProductMethod::ArtifactSave,
            ProductParams::TabOpen(_) => ProductMethod::TabOpen,
            ProductParams::RecordList(_) => ProductMethod::RecordList,
            ProductParams::RecordRead(_) => ProductMethod::RecordRead,
            ProductParams::RecordWrite(_) => ProductMethod::RecordWrite,
            ProductParams::RecordDelete(_) => ProductMethod::RecordDelete,
            ProductParams::ReferenceOpen(_) => ProductMethod::ReferenceOpen,
            ProductParams::ArtifactComments(_) => ProductMethod::ArtifactComments,
            ProductParams::ArtifactReplies(_) => ProductMethod::ArtifactReplies,
            ProductParams::ArtifactComment(_) => ProductMethod::ArtifactComment,
            ProductParams::ArtifactReply(_) => ProductMethod::ArtifactReply,
            ProductParams::ArtifactResolve(_) => ProductMethod::ArtifactResolve,
            ProductParams::AttachmentBegin(_) => ProductMethod::AttachmentBegin,
            ProductParams::AttachmentWrite(_) => ProductMethod::AttachmentWrite,
            ProductParams::AgentAccountList => ProductMethod::AgentAccountList,
            ProductParams::AgentAccountAdd(_) => ProductMethod::AgentAccountAdd,
            ProductParams::AgentAccountRename(_) => ProductMethod::AgentAccountRename,
            ProductParams::AgentAccountSetDefault(_) => ProductMethod::AgentAccountSetDefault,
            ProductParams::AgentAccountSetKey(_) => ProductMethod::AgentAccountSetKey,
            ProductParams::AgentAccountRemove(_) => ProductMethod::AgentAccountRemove,
            ProductParams::AgentAccountSignInCommand(_) => ProductMethod::AgentAccountSignInCommand,
            ProductParams::AgentsList => ProductMethod::AgentsList,
            ProductParams::AgentsDescribe => ProductMethod::AgentsDescribe,
            ProductParams::AgentsApplyLaunchSources(_) => ProductMethod::AgentsApplyLaunchSources,
            ProductParams::AgentsSetLaunchSource(_) => ProductMethod::AgentsSetLaunchSource,
            ProductParams::AgentsSetNativeHooks(_) => ProductMethod::AgentsSetNativeHooks,
            ProductParams::AgentsFollow(_) => ProductMethod::AgentsFollow,
            ProductParams::FollowsStop(_) => ProductMethod::FollowsStop,
            ProductParams::AgentsRuntimeStatus => ProductMethod::AgentsRuntimeStatus,
            ProductParams::AgentsRecheckRuntimes(_) => ProductMethod::AgentsRecheckRuntimes,
            ProductParams::AgentsSetExecutablePath(_) => ProductMethod::AgentsSetExecutablePath,
            ProductParams::AgentsSetEnabled(_) => ProductMethod::AgentsSetEnabled,
            ProductParams::ConversationSetApprovalMode(_) => {
                ProductMethod::ConversationSetApprovalMode
            }
            ProductParams::ConversationSetUsageLimitAutoContinue(_) => {
                ProductMethod::ConversationSetUsageLimitAutoContinue
            }
            ProductParams::ConversationCatalogueHead(_) => ProductMethod::ConversationCatalogueHead,
            ProductParams::ConversationCatalogueManifest(_) => {
                ProductMethod::ConversationCatalogueManifest
            }
            ProductParams::ConversationCatalogueResolve(_) => {
                ProductMethod::ConversationCatalogueResolve
            }
            ProductParams::McpCallTool(_) => ProductMethod::McpCallTool,
            ProductParams::McpReadResource(_) => ProductMethod::McpReadResource,
            ProductParams::McpReleaseApp(_) => ProductMethod::McpReleaseApp,
            ProductParams::McpSendMessage(_) => ProductMethod::McpSendMessage,
            ProductParams::McpUpdateModelContext(_) => ProductMethod::McpUpdateModelContext,
            ProductParams::McpServersList => ProductMethod::McpServersList,
            ProductParams::McpServersSave(_) => ProductMethod::McpServersSave,
            ProductParams::McpServersRemove(_) => ProductMethod::McpServersRemove,
            ProductParams::McpServersInspect(_) => ProductMethod::McpServersInspect,
            ProductParams::McpServersAuthorize(_) => ProductMethod::McpServersAuthorize,
            ProductParams::McpServersRevoke(_) => ProductMethod::McpServersRevoke,
            ProductParams::AppsTrusted => ProductMethod::AppsTrusted,
            ProductParams::AppsUntrust(_) => ProductMethod::AppsUntrust,
            ProductParams::AppsStarter(_) => ProductMethod::AppsStarter,
            ProductParams::AppsReview(_) => ProductMethod::AppsReview,
            ProductParams::AppsInstall(_) => ProductMethod::AppsInstall,
            ProductParams::AppsUpdate(_) => ProductMethod::AppsUpdate,
            ProductParams::AppsInstalled => ProductMethod::AppsInstalled,
            ProductParams::AppsRead(_) => ProductMethod::AppsRead,
            ProductParams::AppsCatalogue => ProductMethod::AppsCatalogue,
            ProductParams::AppsCatalogueRead(_) => ProductMethod::AppsCatalogueRead,
            ProductParams::AppsUninstall(_) => ProductMethod::AppsUninstall,
            ProductParams::AppsApproveVersion(_) => ProductMethod::AppsApproveVersion,
            ProductParams::AppsBlockSource(_) => ProductMethod::AppsBlockSource,
            ProductParams::AppsSetMounted(_) => ProductMethod::AppsSetMounted,
            ProductParams::AppsPermissions(_) => ProductMethod::AppsPermissions,
            ProductParams::AppsSetPermission(_) => ProductMethod::AppsSetPermission,
            ProductParams::AppsIssueCredential(_) => ProductMethod::AppsIssueCredential,
            ProductParams::AppsRevokeCredentials(_) => ProductMethod::AppsRevokeCredentials,
            ProductParams::AppsStop(_) => ProductMethod::AppsStop,
            ProductParams::AppsTransferBegin(_) => ProductMethod::AppsTransferBegin,
            ProductParams::AppsTransferWrite(_) => ProductMethod::AppsTransferWrite,
            ProductParams::AppsTransferRead(_) => ProductMethod::AppsTransferRead,
            ProductParams::PhoneEndpoint(_) => ProductMethod::PhoneEndpoint,
            ProductParams::PhoneAuthorize(_) => ProductMethod::PhoneAuthorize,
            ProductParams::PhoneStatus(_) => ProductMethod::PhoneStatus,
            ProductParams::PairingCreate(_) => ProductMethod::PairingCreate,
            ProductParams::PairingPending => ProductMethod::PairingPending,
            ProductParams::PairingStatus(_) => ProductMethod::PairingStatus,
            ProductParams::PairingApprove(_) => ProductMethod::PairingApprove,
            ProductParams::PairingDeny(_) => ProductMethod::PairingDeny,
            ProductParams::PairingCancel(_) => ProductMethod::PairingCancel,
            ProductParams::PairingSetLinking(_) => ProductMethod::PairingSetLinking,
            ProductParams::PairingSetTunnel(_) => ProductMethod::PairingSetTunnel,
            ProductParams::PairingTunnel => ProductMethod::PairingTunnel,
            ProductParams::GithubLiveEvents(_) => ProductMethod::GithubLiveEvents,
            ProductParams::GithubStatus => ProductMethod::GithubStatus,
            ProductParams::GithubConnect => ProductMethod::GithubConnect,
            ProductParams::DevicesList => ProductMethod::DevicesList,
            ProductParams::GithubCancel => ProductMethod::GithubCancel,
            ProductParams::GithubDisconnect => ProductMethod::GithubDisconnect,
            ProductParams::GithubRepositories => ProductMethod::GithubRepositories,
            ProductParams::GithubFeed(_) => ProductMethod::GithubFeed,
            ProductParams::GithubComments(_) => ProductMethod::GithubComments,
            ProductParams::GithubAddComment(_) => ProductMethod::GithubAddComment,
            ProductParams::GithubReactComment(_) => ProductMethod::GithubReactComment,
            ProductParams::GithubUnreactComment(_) => ProductMethod::GithubUnreactComment,
            ProductParams::PeerEnroll(_) => ProductMethod::PeerEnroll,
            ProductParams::PeerList => ProductMethod::PeerList,
            ProductParams::PeerForget(_) => ProductMethod::PeerForget,
            ProductParams::PeerRelay(_) => ProductMethod::PeerRelay,
            ProductParams::PeerFollow(_) => ProductMethod::PeerFollow,
            ProductParams::RemoteList => ProductMethod::RemoteList,
            ProductParams::RemoteAdd(_) => ProductMethod::RemoteAdd,
            ProductParams::RemoteRemove(_) => ProductMethod::RemoteRemove,
            ProductParams::RemoteCredential(_) => ProductMethod::RemoteCredential,
            ProductParams::GrantsSubscribe(_) => ProductMethod::GrantsSubscribe,
            ProductParams::GrantsPage(_) => ProductMethod::GrantsPage,
            ProductParams::GrantsUnsubscribe(_) => ProductMethod::GrantsUnsubscribe,
            ProductParams::ConversationSubscribe(_) => ProductMethod::ConversationSubscribe,
            ProductParams::ConversationSubscribeList(_) => ProductMethod::ConversationSubscribeList,
            ProductParams::ConversationUnsubscribe(_) => ProductMethod::ConversationUnsubscribe,
            ProductParams::ConversationShare(_) => ProductMethod::ConversationShare,
            ProductParams::ConversationUnshare(_) => ProductMethod::ConversationUnshare,
            ProductParams::ConversationShares(_) => ProductMethod::ConversationShares,
            ProductParams::DirectoryShare(_) => ProductMethod::DirectoryShare,
            ProductParams::DirectoryRevoke(_) => ProductMethod::DirectoryRevoke,
            ProductParams::DirectoryGrants(_) => ProductMethod::DirectoryGrants,
            ProductParams::ConversationPermissionRules(_) => {
                ProductMethod::ConversationPermissionRules
            }
            ProductParams::ConversationRevokePermissionRule(_) => {
                ProductMethod::ConversationRevokePermissionRule
            }
            ProductParams::WorkspacePublish(_) => ProductMethod::WorkspacePublish,
            ProductParams::WorkspaceAnswer(_) => ProductMethod::WorkspaceAnswer,
            ProductParams::WorkspaceRead => ProductMethod::WorkspaceRead,
            ProductParams::WorkspaceArrange(_) => ProductMethod::WorkspaceArrange,
            ProductParams::WorkspaceClosePane(_) => ProductMethod::WorkspaceClosePane,
            ProductParams::ChannelCreate(_) => ProductMethod::ChannelCreate,
            ProductParams::OwnerTransfer(_) => ProductMethod::OwnerTransfer,
            ProductParams::OwnerChoices => ProductMethod::OwnerChoices,
            ProductParams::OwnerPeople(_) => ProductMethod::OwnerPeople,
            ProductParams::ChannelList(_) => ProductMethod::ChannelList,
            ProductParams::ChannelSetCoordinator(_) => ProductMethod::ChannelSetCoordinator,
            ProductParams::ChannelSetDefaults(_) => ProductMethod::ChannelSetDefaults,
            ProductParams::ChannelSetHome(_) => ProductMethod::ChannelSetHome,
            ProductParams::ChannelFolderPack(_) => ProductMethod::ChannelFolderPack,
            ProductParams::ChannelFolderRead(_) => ProductMethod::ChannelFolderRead,
            ProductParams::ChannelIcon(_) => ProductMethod::ChannelIcon,
            ProductParams::ChannelFolderSeed(_) => ProductMethod::ChannelFolderSeed,
            ProductParams::ReplyStyleRead(_) => ProductMethod::ReplyStyleRead,
            ProductParams::ReplyStyleSet(_) => ProductMethod::ReplyStyleSet,
            ProductParams::ConversationSubscribeEvents(_) => {
                ProductMethod::ConversationSubscribeEvents
            }
            ProductParams::ConversationReadEarlier(_) => ProductMethod::ConversationReadEarlier,
            ProductParams::ConversationWhoami(_) => ProductMethod::ConversationWhoami,
            ProductParams::ConversationReadTranscript(_) => {
                ProductMethod::ConversationReadTranscript
            }
            ProductParams::ConversationSearchTranscript(_) => {
                ProductMethod::ConversationSearchTranscript
            }
            ProductParams::ConversationReadAttachment(_) => {
                ProductMethod::ConversationReadAttachment
            }
            ProductParams::ConversationPeek(_) => ProductMethod::ConversationPeek,
            ProductParams::ConversationSetModel(_) => ProductMethod::ConversationSetModel,
            ProductParams::ConversationSwitchAgent(_) => ProductMethod::ConversationSwitchAgent,
            ProductParams::ConversationStartFresh(_) => ProductMethod::ConversationStartFresh,
            ProductParams::ConversationFork(_) => ProductMethod::ConversationFork,
            ProductParams::VaultStatus => ProductMethod::VaultStatus,
            ProductParams::VaultSetup(_) => ProductMethod::VaultSetup,
            ProductParams::VaultUnlock(_) => ProductMethod::VaultUnlock,
            ProductParams::VaultChangePassphrase(_) => ProductMethod::VaultChangePassphrase,
            ProductParams::VaultMakeRecoveryCode => ProductMethod::VaultMakeRecoveryCode,
            ProductParams::VaultConfirmRecoveryCode(_) => ProductMethod::VaultConfirmRecoveryCode,
            ProductParams::VaultUnlockWithRecoveryCode(_) => {
                ProductMethod::VaultUnlockWithRecoveryCode
            }
            ProductParams::VaultLock => ProductMethod::VaultLock,
            ProductParams::BoatStatus => ProductMethod::BoatStatus,
            ProductParams::BoatSave(_) => ProductMethod::BoatSave,
            ProductParams::BoatSignIn => ProductMethod::BoatSignIn,
            ProductParams::BoatCancelSignIn => ProductMethod::BoatCancelSignIn,
            ProductParams::BoatDisconnect => ProductMethod::BoatDisconnect,
            ProductParams::Agent37Status => ProductMethod::Agent37Status,
            ProductParams::Agent37Save(_) => ProductMethod::Agent37Save,
            ProductParams::Agent37Disconnect => ProductMethod::Agent37Disconnect,
            ProductParams::CloudRead => ProductMethod::CloudRead,
            ProductParams::CloudChoose(_) => ProductMethod::CloudChoose,
            ProductParams::PreviewOpen(_) => ProductMethod::PreviewOpen,
            ProductParams::CloudAwsProfiles => ProductMethod::CloudAwsProfiles,
            ProductParams::CloudAwsBegin(_) => ProductMethod::CloudAwsBegin,
            ProductParams::CloudAwsRead => ProductMethod::CloudAwsRead,
            ProductParams::CloudAwsPlan(_) => ProductMethod::CloudAwsPlan,
            ProductParams::CloudAwsBack(_) => ProductMethod::CloudAwsBack,
            ProductParams::CloudAwsApprove(_) => ProductMethod::CloudAwsApprove,
            ProductParams::CloudAwsRemove(_) => ProductMethod::CloudAwsRemove,
            ProductParams::CloudAwsAgain(_) => ProductMethod::CloudAwsAgain,
            ProductParams::CloudAwsClose(_) => ProductMethod::CloudAwsClose,
            ProductParams::CloudAwsGateway(_) => ProductMethod::CloudAwsGateway,
            ProductParams::CloudBoxesList => ProductMethod::CloudBoxesList,
            ProductParams::CloudBoxesCreate(_) => ProductMethod::CloudBoxesCreate,
            ProductParams::CloudBoxesEnsure(_) => ProductMethod::CloudBoxesEnsure,
            ProductParams::CloudBoxesWake(_) => ProductMethod::CloudBoxesWake,
            ProductParams::CloudBoxesSleep(_) => ProductMethod::CloudBoxesSleep,
            ProductParams::CloudBoxesRename(_) => ProductMethod::CloudBoxesRename,
            ProductParams::CloudBoxesDelete(_) => ProductMethod::CloudBoxesDelete,
            ProductParams::ConversationWebhookCursor(_) => ProductMethod::ConversationWebhookCursor,
            ProductParams::ConversationWebhookReset(_) => ProductMethod::ConversationWebhookReset,
            ProductParams::ConversationResetSandbox(_) => ProductMethod::ConversationResetSandbox,
            ProductParams::VoiceStatus => ProductMethod::VoiceStatus,
            ProductParams::VoiceSaveKey(_) => ProductMethod::VoiceSaveKey,
            ProductParams::VoiceForgetKey => ProductMethod::VoiceForgetKey,
            ProductParams::VoiceStartCall(_) => ProductMethod::VoiceStartCall,
            ProductParams::VoiceRead(_) => ProductMethod::VoiceRead,
            ProductParams::VoiceRenewCall(_) => ProductMethod::VoiceRenewCall,
            ProductParams::VoiceEndCall(_) => ProductMethod::VoiceEndCall,
            ProductParams::TerminalOpen(_) => ProductMethod::TerminalOpen,
            ProductParams::TerminalList => ProductMethod::TerminalList,
            ProductParams::TerminalAttach(_) => ProductMethod::TerminalAttach,
            ProductParams::TerminalFocus(_) => ProductMethod::TerminalFocus,
            ProductParams::TerminalFit(_) => ProductMethod::TerminalFit,
            ProductParams::TerminalDetach(_) => ProductMethod::TerminalDetach,
            ProductParams::TerminalInput(_) => ProductMethod::TerminalInput,
            ProductParams::TerminalHistory(_) => ProductMethod::TerminalHistory,
            ProductParams::TerminalRead(_) => ProductMethod::TerminalRead,
            ProductParams::TerminalClose(_) => ProductMethod::TerminalClose,
            ProductParams::TerminalRename(_) => ProductMethod::TerminalRename,
            ProductParams::TerminalResumeSettings => ProductMethod::TerminalResumeSettings,
            ProductParams::TerminalSetResumeSettings(_) => ProductMethod::TerminalSetResumeSettings,
            ProductParams::TerminalForgetSaved(_) => ProductMethod::TerminalForgetSaved,
            ProductParams::IssueCreate(_) => ProductMethod::IssueCreate,
            ProductParams::IssueList(_) => ProductMethod::IssueList,
            ProductParams::IssueRead(_) => ProductMethod::IssueRead,
            ProductParams::IssueSlot(_) => ProductMethod::IssueSlot,
            ProductParams::IssueSlotCall(_) => ProductMethod::IssueSlotCall,
            ProductParams::IssueSlotClose(_) => ProductMethod::IssueSlotClose,
            ProductParams::IssueReadText(_) => ProductMethod::IssueReadText,
            ProductParams::IssueUpdate(_) => ProductMethod::IssueUpdate,
            ProductParams::IssueSetStatus(_) => ProductMethod::IssueSetStatus,
            ProductParams::IssueHandOff(_) => ProductMethod::IssueHandOff,
            ProductParams::IssueSetHelper(_) => ProductMethod::IssueSetHelper,
            ProductParams::IssueComment(_) => ProductMethod::IssueComment,
            ProductParams::IssueLinkExternal(_) => ProductMethod::IssueLinkExternal,
            ProductParams::ChangesRead(_) => ProductMethod::ChangesRead,
            ProductParams::ChangesFile(_) => ProductMethod::ChangesFile,
            ProductParams::ChangesGuideRead(_) => ProductMethod::ChangesGuideRead,
            ProductParams::ChangesGuideSet(_) => ProductMethod::ChangesGuideSet,
            ProductParams::IssueReadSource(_) => ProductMethod::IssueReadSource,
            ProductParams::IssueSetSource(_) => ProductMethod::IssueSetSource,
            ProductParams::IssueSync(_) => ProductMethod::IssueSync,
            ProductParams::IssueReadGithub(_) => ProductMethod::IssueReadGithub,
            ProductParams::IssueFollow(_) => ProductMethod::IssueFollow,
            ProductParams::IssueChildren(_) => ProductMethod::IssueChildren,
            ProductParams::ShareGrant(_) => ProductMethod::ShareGrant,
            ProductParams::ShareRevoke(_) => ProductMethod::ShareRevoke,
            ProductParams::ShareList(_) => ProductMethod::ShareList,
            ProductParams::ShareReceived(_) => ProductMethod::ShareReceived,
            ProductParams::ShareChats(_) => ProductMethod::ShareChats,
            ProductParams::ShareCandidates(_) => ProductMethod::ShareCandidates,
            ProductParams::OrgKeys => ProductMethod::OrgKeys,
            ProductParams::OrgAttestGateway(_) => ProductMethod::OrgAttestGateway,
            ProductParams::OrgAttestSession(_) => ProductMethod::OrgAttestSession,
            ProductParams::ShareOffer(_) => ProductMethod::ShareOffer,
            ProductParams::ShareOfferRevoke(_) => ProductMethod::ShareOfferRevoke,
            ProductParams::ShareOffers(_) => ProductMethod::ShareOffers,
            ProductParams::OrgLink(_) => ProductMethod::OrgLink,
            ProductParams::OrgGatewayProof(_) => ProductMethod::OrgGatewayProof,
            ProductParams::OrgUnlink => ProductMethod::OrgUnlink,
            ProductParams::EnterpriseStatus => ProductMethod::EnterpriseStatus,
            ProductParams::EnterpriseLeave => ProductMethod::EnterpriseLeave,
            ProductParams::EnterpriseInspectInvite(_) => ProductMethod::EnterpriseInspectInvite,
            ProductParams::EnterpriseJoin(_) => ProductMethod::EnterpriseJoin,
            ProductParams::EnterpriseRepin(_) => ProductMethod::EnterpriseRepin,
            ProductParams::EnterpriseInvites => ProductMethod::EnterpriseInvites,
            ProductParams::EnterprisePrepareAdmin(_) => ProductMethod::EnterprisePrepareAdmin,
            ProductParams::EnterpriseInvite(_) => ProductMethod::EnterpriseInvite,
            ProductParams::EnterpriseWithdrawInvite(_) => ProductMethod::EnterpriseWithdrawInvite,
            ProductParams::EnterpriseRemoveOrg(_) => ProductMethod::EnterpriseRemoveOrg,
            ProductParams::EnterpriseSetPolicy(_) => ProductMethod::EnterpriseSetPolicy,
            ProductParams::EnterpriseSetIdentity(_) => ProductMethod::EnterpriseSetIdentity,
            ProductParams::EnterpriseAdminsSet(_) => ProductMethod::EnterpriseAdminsSet,
            ProductParams::EnterprisePersonRename(_) => ProductMethod::EnterprisePersonRename,
            ProductParams::EnterprisePersonSuspend(_) => ProductMethod::EnterprisePersonSuspend,
            ProductParams::EnterprisePersonRemove(_) => ProductMethod::EnterprisePersonRemove,
            ProductParams::EnterprisePersonRestore(_) => ProductMethod::EnterprisePersonRestore,
            ProductParams::EnterprisePeople(_) => ProductMethod::EnterprisePeople,
            ProductParams::OrgPolicyGet => ProductMethod::OrgPolicyGet,
            ProductParams::OrgPolicySet(_) => ProductMethod::OrgPolicySet,
            ProductParams::DirectorySearch(_) => ProductMethod::DirectorySearch,
            ProductParams::DirectoryTeams(_) => ProductMethod::DirectoryTeams,
            ProductParams::OrgLinkStatus => ProductMethod::OrgLinkStatus,
            ProductParams::GuestRefresh(_) => ProductMethod::GuestRefresh,
            ProductParams::GuestKey => ProductMethod::GuestKey,
            ProductParams::GuestDial(_) => ProductMethod::GuestDial,
            ProductParams::GuestHangUp(_) => ProductMethod::GuestHangUp,
            ProductParams::VisitorStatement(_) => ProductMethod::VisitorStatement,
            ProductParams::BudgetList => ProductMethod::BudgetList,
            ProductParams::BudgetSet(_) => ProductMethod::BudgetSet,
            ProductParams::BudgetRemove(_) => ProductMethod::BudgetRemove,
            ProductParams::ModelUsageList(_) => ProductMethod::ModelUsageList,
            ProductParams::UsageSummary(_) => ProductMethod::UsageSummary,
            ProductParams::ModelAccountGet(_) => ProductMethod::ModelAccountGet,
            ProductParams::ModelAccountSetKey(_) => ProductMethod::ModelAccountSetKey,
            ProductParams::ModelAccountClearKey(_) => ProductMethod::ModelAccountClearKey,
            ProductParams::ProfileList(_) => ProductMethod::ProfileList,
            ProductParams::ProfileSave(_) => ProductMethod::ProfileSave,
            ProductParams::ProfileRemove(_) => ProductMethod::ProfileRemove,
            ProductParams::ProfileAttachConnector(_) => ProductMethod::ProfileAttachConnector,
            ProductParams::ProfileDetachConnector(_) => ProductMethod::ProfileDetachConnector,
            ProductParams::ConnectorList(_) => ProductMethod::ConnectorList,
            ProductParams::ConnectorCreate(_) => ProductMethod::ConnectorCreate,
            ProductParams::ConnectorRemove(_) => ProductMethod::ConnectorRemove,
            ProductParams::ConversationSetProfile(_) => ProductMethod::ConversationSetProfile,
            ProductParams::ConnectorAuthorize(_) => ProductMethod::ConnectorAuthorize,
            ProductParams::ConnectorRevoke(_) => ProductMethod::ConnectorRevoke,
            ProductParams::GithubAppRead(_) => ProductMethod::GithubAppRead,
            ProductParams::GithubAppRegister(_) => ProductMethod::GithubAppRegister,
            ProductParams::NessaCloudStatus => ProductMethod::NessaCloudStatus,
            ProductParams::NessaCloudSignIn => ProductMethod::NessaCloudSignIn,
            ProductParams::NessaCloudCancelSignIn => ProductMethod::NessaCloudCancelSignIn,
            ProductParams::NessaCloudDisconnect => ProductMethod::NessaCloudDisconnect,
            ProductParams::NessaCloudHooksList => ProductMethod::NessaCloudHooksList,
            ProductParams::NessaCloudHooksCreate(_) => ProductMethod::NessaCloudHooksCreate,
            ProductParams::NessaCloudHooksSetSigningSecret(_) => {
                ProductMethod::NessaCloudHooksSetSigningSecret
            }
            ProductParams::NessaCloudHooksRevoke(_) => ProductMethod::NessaCloudHooksRevoke,
            ProductParams::NessaCloudHooksDeadLetters => ProductMethod::NessaCloudHooksDeadLetters,
            ProductParams::NessaCloudHooksDismissDeadLetter(_) => {
                ProductMethod::NessaCloudHooksDismissDeadLetter
            }
            ProductParams::ArtifactCreate(_) => ProductMethod::ArtifactCreate,
            ProductParams::ArtifactRename(_) => ProductMethod::ArtifactRename,
            ProductParams::ArtifactMove(_) => ProductMethod::ArtifactMove,
            ProductParams::ArtifactDelete(_) => ProductMethod::ArtifactDelete,
            ProductParams::ArtifactChats(_) => ProductMethod::ArtifactChats,
            ProductParams::ArtifactLink(_) => ProductMethod::ArtifactLink,
            ProductParams::ArtifactUnlink(_) => ProductMethod::ArtifactUnlink,
            ProductParams::ArtifactFollow(_) => ProductMethod::ArtifactFollow,
            ProductParams::FolderList(_) => ProductMethod::FolderList,
            ProductParams::FolderCreate(_) => ProductMethod::FolderCreate,
            ProductParams::FolderRename(_) => ProductMethod::FolderRename,
            ProductParams::FolderMove(_) => ProductMethod::FolderMove,
            ProductParams::FolderDelete(_) => ProductMethod::FolderDelete,
            ProductParams::DocJoin(_) => ProductMethod::DocJoin,
            ProductParams::DocKeep(_) => ProductMethod::DocKeep,
            ProductParams::DocPersonKey => ProductMethod::DocPersonKey,
            ProductParams::DocPart(_) => ProductMethod::DocPart,
            ProductParams::DocChange(_) => ProductMethod::DocChange,
            ProductParams::DocPresence(_) => ProductMethod::DocPresence,
            ProductParams::DocDone(_) => ProductMethod::DocDone,
            ProductParams::DocLeave(_) => ProductMethod::DocLeave,
            ProductParams::PageList(_) => ProductMethod::PageList,
            ProductParams::PageFind(_) => ProductMethod::PageFind,
            ProductParams::PageRead(_) => ProductMethod::PageRead,
            ProductParams::PageReleases(_) => ProductMethod::PageReleases,
            ProductParams::PageSaves(_) => ProductMethod::PageSaves,
            ProductParams::PageVisits(_) => ProductMethod::PageVisits,
            ProductParams::PagePublish(_) => ProductMethod::PagePublish,
            ProductParams::PageRestore(_) => ProductMethod::PageRestore,
            ProductParams::PageRestoreSave(_) => ProductMethod::PageRestoreSave,
            ProductParams::PageSetAccess(_) => ProductMethod::PageSetAccess,
            ProductParams::PageReplaceLink(_) => ProductMethod::PageReplaceLink,
            ProductParams::PageSetOptions(_) => ProductMethod::PageSetOptions,
            ProductParams::PageSetLive(_) => ProductMethod::PageSetLive,
            ProductParams::PageSetServerUnlock(_) => ProductMethod::PageSetServerUnlock,
            ProductParams::PageTakeDown(_) => ProductMethod::PageTakeDown,
            ProductParams::PageDelete(_) => ProductMethod::PageDelete,
            ProductParams::PageInvite(_) => ProductMethod::PageInvite,
            ProductParams::PageSetRole(_) => ProductMethod::PageSetRole,
            ProductParams::PageRemovePerson(_) => ProductMethod::PageRemovePerson,
            ProductParams::PagePublishDraft(_) => ProductMethod::PagePublishDraft,
            ProductParams::PageCloseDraft(_) => ProductMethod::PageCloseDraft,
            ProductParams::PagePeople(_) => ProductMethod::PagePeople,
            ProductParams::PageCopy(_) => ProductMethod::PageCopy,
            ProductParams::PageCheckOut(_) => ProductMethod::PageCheckOut,
            ProductParams::PageStanding(_) => ProductMethod::PageStanding,
            ProductParams::CopiesStatus => ProductMethod::CopiesStatus,
            ProductParams::CopiesSet(_) => ProductMethod::CopiesSet,
            ProductParams::CopiesSetArtifact(_) => ProductMethod::CopiesSetArtifact,
            ProductParams::CopiesComputers(_) => ProductMethod::CopiesComputers,
            ProductParams::CopiesList(_) => ProductMethod::CopiesList,
            ProductParams::CopiesFind(_) => ProductMethod::CopiesFind,
            ProductParams::CopiesRead(_) => ProductMethod::CopiesRead,
            ProductParams::AccountKeyStatus => ProductMethod::AccountKeyStatus,
            ProductParams::AccountKeyCreate(_) => ProductMethod::AccountKeyCreate,
            ProductParams::AccountKeyRequestApproval(_) => ProductMethod::AccountKeyRequestApproval,
            ProductParams::AccountKeyConfirmRequest(_) => ProductMethod::AccountKeyConfirmRequest,
            ProductParams::AccountKeyCancelRequest(_) => ProductMethod::AccountKeyCancelRequest,
            ProductParams::AccountKeyApprovals(_) => ProductMethod::AccountKeyApprovals,
            ProductParams::AccountKeyApprove(_) => ProductMethod::AccountKeyApprove,
            ProductParams::AccountKeyDeny(_) => ProductMethod::AccountKeyDeny,
            ProductParams::AccountKeyRecover(_) => ProductMethod::AccountKeyRecover,
            ProductParams::AccountKeyDevices(_) => ProductMethod::AccountKeyDevices,
            ProductParams::AccountKeyRemoveDevice(_) => ProductMethod::AccountKeyRemoveDevice,
            ProductParams::AccountKeyReplaceCode(_) => ProductMethod::AccountKeyReplaceCode,
            ProductParams::AccountKeyAcceptReplaced(_) => ProductMethod::AccountKeyAcceptReplaced,
            ProductParams::AccountKeySetServerAccess(_) => ProductMethod::AccountKeySetServerAccess,
            ProductParams::AccountKeyUnlocks(_) => ProductMethod::AccountKeyUnlocks,
            ProductParams::NessaCloudUsage => ProductMethod::NessaCloudUsage,
            ProductParams::ComputeAccounts => ProductMethod::ComputeAccounts,
            ProductParams::ComputeConnect(_) => ProductMethod::ComputeConnect,
            ProductParams::ComputeDisconnect(_) => ProductMethod::ComputeDisconnect,
            ProductParams::ComputePrices => ProductMethod::ComputePrices,
            ProductParams::ComputeOffers(_) => ProductMethod::ComputeOffers,
            ProductParams::ComputeGroups(_) => ProductMethod::ComputeGroups,
            ProductParams::ComputeGroup(_) => ProductMethod::ComputeGroup,
            ProductParams::ComputeStart(_) => ProductMethod::ComputeStart,
            ProductParams::ComputeStop(_) => ProductMethod::ComputeStop,
            ProductParams::ComputeAddresses(_) => ProductMethod::ComputeAddresses,
            ProductParams::ComputeRun(_) => ProductMethod::ComputeRun,
            ProductParams::ComputeStartJob(_) => ProductMethod::ComputeStartJob,
            ProductParams::ComputeReadJob(_) => ProductMethod::ComputeReadJob,
            ProductParams::ComputeStopJob(_) => ProductMethod::ComputeStopJob,
        }
    }
}
impl From<nessa_types::app_rights::AppRight> for AppRight {
    fn from(right: nessa_types::app_rights::AppRight) -> Self {
        match right {
            nessa_types::app_rights::AppRight::ChatsRead => Self::ChatsRead,
            nessa_types::app_rights::AppRight::ChatsChange => Self::ChatsChange,
            nessa_types::app_rights::AppRight::ChatsReadEverywhere => Self::ChatsReadEverywhere,
            nessa_types::app_rights::AppRight::ChatsChangeEverywhere => Self::ChatsChangeEverywhere,
            nessa_types::app_rights::AppRight::IssuesRead => Self::IssuesRead,
            nessa_types::app_rights::AppRight::IssuesChange => Self::IssuesChange,
            nessa_types::app_rights::AppRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            nessa_types::app_rights::AppRight::IssuesChangeEverywhere => {
                Self::IssuesChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ArtifactsRead => Self::ArtifactsRead,
            nessa_types::app_rights::AppRight::ArtifactsChange => Self::ArtifactsChange,
            nessa_types::app_rights::AppRight::ArtifactsReadEverywhere => {
                Self::ArtifactsReadEverywhere
            }
            nessa_types::app_rights::AppRight::ArtifactsChangeEverywhere => {
                Self::ArtifactsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::RecordsRead => Self::RecordsRead,
            nessa_types::app_rights::AppRight::RecordsChange => Self::RecordsChange,
            nessa_types::app_rights::AppRight::WorkspaceChange => Self::WorkspaceChange,
            nessa_types::app_rights::AppRight::WorkspaceReadEverywhere => {
                Self::WorkspaceReadEverywhere
            }
            nessa_types::app_rights::AppRight::WorkspaceChangeEverywhere => {
                Self::WorkspaceChangeEverywhere
            }
            nessa_types::app_rights::AppRight::DevicesReadEverywhere => Self::DevicesReadEverywhere,
            nessa_types::app_rights::AppRight::DevicesChangeEverywhere => {
                Self::DevicesChangeEverywhere
            }
            nessa_types::app_rights::AppRight::TerminalsReadEverywhere => {
                Self::TerminalsReadEverywhere
            }
            nessa_types::app_rights::AppRight::TerminalsChangeEverywhere => {
                Self::TerminalsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::SharingRead => Self::SharingRead,
            nessa_types::app_rights::AppRight::SharingChange => Self::SharingChange,
            nessa_types::app_rights::AppRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            nessa_types::app_rights::AppRight::SharingChangeEverywhere => {
                Self::SharingChangeEverywhere
            }
            nessa_types::app_rights::AppRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            nessa_types::app_rights::AppRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            nessa_types::app_rights::AppRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            nessa_types::app_rights::AppRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            nessa_types::app_rights::AppRight::AgentsRead => Self::AgentsRead,
            nessa_types::app_rights::AppRight::AgentsChangeEverywhere => {
                Self::AgentsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ProjectsRead => Self::ProjectsRead,
            nessa_types::app_rights::AppRight::ProjectsChange => Self::ProjectsChange,
            nessa_types::app_rights::AppRight::ProjectsReadEverywhere => {
                Self::ProjectsReadEverywhere
            }
            nessa_types::app_rights::AppRight::ProjectsChangeEverywhere => {
                Self::ProjectsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            nessa_types::app_rights::AppRight::ComputeChangeEverywhere => {
                Self::ComputeChangeEverywhere
            }
            nessa_types::app_rights::AppRight::Everything => Self::Everything,
        }
    }
}
impl From<AppRight> for nessa_types::app_rights::AppRight {
    fn from(right: AppRight) -> Self {
        match right {
            AppRight::ChatsRead => Self::ChatsRead,
            AppRight::ChatsChange => Self::ChatsChange,
            AppRight::ChatsReadEverywhere => Self::ChatsReadEverywhere,
            AppRight::ChatsChangeEverywhere => Self::ChatsChangeEverywhere,
            AppRight::IssuesRead => Self::IssuesRead,
            AppRight::IssuesChange => Self::IssuesChange,
            AppRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            AppRight::IssuesChangeEverywhere => Self::IssuesChangeEverywhere,
            AppRight::ArtifactsRead => Self::ArtifactsRead,
            AppRight::ArtifactsChange => Self::ArtifactsChange,
            AppRight::ArtifactsReadEverywhere => Self::ArtifactsReadEverywhere,
            AppRight::ArtifactsChangeEverywhere => Self::ArtifactsChangeEverywhere,
            AppRight::RecordsRead => Self::RecordsRead,
            AppRight::RecordsChange => Self::RecordsChange,
            AppRight::WorkspaceChange => Self::WorkspaceChange,
            AppRight::WorkspaceReadEverywhere => Self::WorkspaceReadEverywhere,
            AppRight::WorkspaceChangeEverywhere => Self::WorkspaceChangeEverywhere,
            AppRight::DevicesReadEverywhere => Self::DevicesReadEverywhere,
            AppRight::DevicesChangeEverywhere => Self::DevicesChangeEverywhere,
            AppRight::TerminalsReadEverywhere => Self::TerminalsReadEverywhere,
            AppRight::TerminalsChangeEverywhere => Self::TerminalsChangeEverywhere,
            AppRight::SharingRead => Self::SharingRead,
            AppRight::SharingChange => Self::SharingChange,
            AppRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            AppRight::SharingChangeEverywhere => Self::SharingChangeEverywhere,
            AppRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            AppRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            AppRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            AppRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            AppRight::AgentsRead => Self::AgentsRead,
            AppRight::AgentsChangeEverywhere => Self::AgentsChangeEverywhere,
            AppRight::ProjectsRead => Self::ProjectsRead,
            AppRight::ProjectsChange => Self::ProjectsChange,
            AppRight::ProjectsReadEverywhere => Self::ProjectsReadEverywhere,
            AppRight::ProjectsChangeEverywhere => Self::ProjectsChangeEverywhere,
            AppRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            AppRight::ComputeChangeEverywhere => Self::ComputeChangeEverywhere,
            AppRight::Everything => Self::Everything,
        }
    }
}
pub const PRODUCT_VERSION: u64 = 1;
pub const PRODUCT_SESSION_PATH: &str = "/session";
