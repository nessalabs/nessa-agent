#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde::Serialize;
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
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
    pub const GRANTS_FOLLOW: &str = "grants.follow";
    pub const CONVERSATION_SHARE: &str = "conversation.share";
    pub const CONVERSATION_UNSHARE: &str = "conversation.unshare";
    pub const CONVERSATION_SHARES: &str = "conversation.shares";
    pub const DIRECTORY_SHARE: &str = "directory.share";
    pub const DIRECTORY_REVOKE: &str = "directory.revoke";
    pub const DIRECTORY_GRANTS: &str = "directory.grants";
    pub const OWNER_TRANSFER: &str = "owner.transfer";
    pub const OWNER_CHOICES: &str = "owner.choices";
    pub const OWNER_PEOPLE: &str = "owner.people";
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
    pub const PROFILE_LIST: &str = "profile.list";
    pub const PROFILE_SAVE: &str = "profile.save";
    pub const PROFILE_REMOVE: &str = "profile.remove";
    pub const PROFILE_ATTACH_CONNECTOR: &str = "profile.attachConnector";
    pub const PROFILE_DETACH_CONNECTOR: &str = "profile.detachConnector";
    pub const CONNECTOR_LIST: &str = "connector.list";
    pub const CONNECTOR_CREATE: &str = "connector.create";
    pub const CONNECTOR_REMOVE: &str = "connector.remove";
    pub const CONNECTOR_AUTHORIZE: &str = "connector.authorize";
    pub const CONNECTOR_REVOKE: &str = "connector.revoke";
    pub const GITHUB_APP_READ: &str = "githubApp.read";
    pub const GITHUB_APP_REGISTER: &str = "githubApp.register";
    pub const ALL: &[&str] = &[
        CREDENTIAL_ISSUE,
        CREDENTIAL_ISSUE_WINDOW,
        CREDENTIAL_LIST,
        CREDENTIAL_REVOKE,
        GROUP_LIST,
        GROUP_MEMBERS,
        GROUP_CREATE,
        PERSON_RENAME,
        PERSON_MEMBERSHIP,
        PERSON_INVITE,
        PERSON_INVITES,
        PERSON_WITHDRAW_INVITE,
        PERSON_REMOVE,
        PERSON_RESTORE,
        PERSON_SET_ROLE,
        GROUP_RENAME,
        GROUP_MOVE,
        GROUP_DELETE,
        GROUP_ADD_MEMBER,
        GROUP_REMOVE_MEMBER,
        BROWSER_LOGIN_CODE,
        GRANTS_FOLLOW,
        CONVERSATION_SHARE,
        CONVERSATION_UNSHARE,
        CONVERSATION_SHARES,
        DIRECTORY_SHARE,
        DIRECTORY_REVOKE,
        DIRECTORY_GRANTS,
        OWNER_TRANSFER,
        OWNER_CHOICES,
        OWNER_PEOPLE,
        SHARE_GRANT,
        SHARE_REVOKE,
        SHARE_LIST,
        SHARE_RECEIVED,
        SHARE_CHATS,
        SHARE_CANDIDATES,
        ORG_KEYS,
        ORG_ATTEST_GATEWAY,
        ORG_ATTEST_SESSION,
        SHARE_OFFER,
        SHARE_OFFER_REVOKE,
        SHARE_OFFERS,
        ORG_LINK,
        ORG_GATEWAY_PROOF,
        ORG_UNLINK,
        ENTERPRISE_STATUS,
        ENTERPRISE_LEAVE,
        ENTERPRISE_INSPECT_INVITE,
        ENTERPRISE_JOIN,
        ENTERPRISE_REPIN,
        ENTERPRISE_INVITES,
        ENTERPRISE_PREPARE_ADMIN,
        ENTERPRISE_INVITE,
        ENTERPRISE_WITHDRAW_INVITE,
        ENTERPRISE_REMOVE_ORG,
        ENTERPRISE_SET_POLICY,
        ENTERPRISE_SET_IDENTITY,
        ENTERPRISE_ADMINS_SET,
        ENTERPRISE_PERSON_RENAME,
        ENTERPRISE_PERSON_SUSPEND,
        ENTERPRISE_PERSON_REMOVE,
        ENTERPRISE_PERSON_RESTORE,
        ENTERPRISE_PEOPLE,
        ORG_POLICY_GET,
        ORG_POLICY_SET,
        DIRECTORY_SEARCH,
        DIRECTORY_TEAMS,
        ORG_LINK_STATUS,
        GUEST_REFRESH,
        GUEST_KEY,
        GUEST_DIAL,
        GUEST_HANG_UP,
        VISITOR_STATEMENT,
        PROFILE_LIST,
        PROFILE_SAVE,
        PROFILE_REMOVE,
        PROFILE_ATTACH_CONNECTOR,
        PROFILE_DETACH_CONNECTOR,
        CONNECTOR_LIST,
        CONNECTOR_CREATE,
        CONNECTOR_REMOVE,
        CONNECTOR_AUTHORIZE,
        CONNECTOR_REVOKE,
        GITHUB_APP_READ,
        GITHUB_APP_REGISTER,
    ];
}
#[derive(Serialize)]
#[serde(untagged)]
pub enum CredentialIssueAnswer {
    IssuedCredentialResult(shapes::IssuedCredentialResult),
    ExistingCredentialResult(shapes::ExistingCredentialResult),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialIssueError {
    CredentialCapacity,
    CredentialConflict,
    CredentialStoreUnavailable,
    DisplayNameRequired,
}
impl ErrorCode for CredentialIssueError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CredentialCapacity => "credential_capacity",
            Self::CredentialConflict => "credential_conflict",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
            Self::DisplayNameRequired => "display_name_required",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialIssueWindowError {
    CredentialCapacity,
    CredentialConflict,
    CredentialNotFound,
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialIssueWindowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CredentialCapacity => "credential_capacity",
            Self::CredentialConflict => "credential_conflict",
            Self::CredentialNotFound => "credential_not_found",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialListError {
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialRevokeError {
    AuditUnavailable,
    CredentialCapacity,
    CredentialConflict,
    CredentialNotFound,
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::CredentialCapacity => "credential_capacity",
            Self::CredentialConflict => "credential_conflict",
            Self::CredentialNotFound => "credential_not_found",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupListError {
    GroupStoreUnavailable,
}
impl ErrorCode for GroupListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMembersError {
    GroupNotFound,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupMembersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCreateError {
    GroupParentNotFound,
    GroupTooDeep,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonRenameError {
    PersonNotFound,
    PersonCapacity,
    PersonStoreUnavailable,
}
impl ErrorCode for PersonRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonMembershipError {}
impl ErrorCode for PersonMembershipError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonInviteError {
    PersonCapacity,
    PersonStoreUnavailable,
    MembershipManagedByProvider,
    PersonStandingConflict,
}
impl ErrorCode for PersonInviteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonInvitesError {
    PersonStoreUnavailable,
    MembershipManagedByProvider,
}
impl ErrorCode for PersonInvitesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonWithdrawInviteError {
    PersonCapacity,
    PersonStoreUnavailable,
    MembershipManagedByProvider,
    InviteNotFound,
    PersonStandingConflict,
}
impl ErrorCode for PersonWithdrawInviteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::InviteNotFound => "invite_not_found",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonRemoveError {
    PersonNotFound,
    PersonCapacity,
    PersonStoreUnavailable,
    MembershipManagedByProvider,
    PersonStandingConflict,
    PersonLastAdmin,
}
impl ErrorCode for PersonRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonRestoreError {
    PersonNotFound,
    PersonCapacity,
    PersonStoreUnavailable,
    MembershipManagedByProvider,
    PersonStandingConflict,
}
impl ErrorCode for PersonRestoreError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonSetRoleError {
    PersonNotFound,
    PersonCapacity,
    PersonStoreUnavailable,
    MembershipManagedByProvider,
    PersonStandingConflict,
    PersonLastAdmin,
}
impl ErrorCode for PersonSetRoleError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonCapacity => "person_capacity",
            Self::PersonStoreUnavailable => "person_store_unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRenameError {
    GroupNotFound,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMoveError {
    GroupNotFound,
    GroupParentNotFound,
    GroupRootFixed,
    GroupCycle,
    GroupTooDeep,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupCycle => "group_cycle",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupDeleteError {
    GroupNotFound,
    GroupRootFixed,
    GroupHasChildren,
    GroupOwnsResources,
    GroupHasShares,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupHasChildren => "group_has_children",
            Self::GroupOwnsResources => "group_owns_resources",
            Self::GroupHasShares => "group_has_shares",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupAddMemberError {
    GroupNotFound,
    GroupRootFixed,
    GroupAlreadyMember,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupAddMemberError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupAlreadyMember => "group_already_member",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRemoveMemberError {
    GroupNotFound,
    GroupRootFixed,
    GroupNotMember,
    GroupMemberNotFound,
    GroupCapacity,
    GroupStoreUnavailable,
}
impl ErrorCode for GroupRemoveMemberError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupNotMember => "group_not_member",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupCapacity => "group_capacity",
            Self::GroupStoreUnavailable => "group_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserLoginCodeError {
    BrowserLoginCodesFull,
}
impl ErrorCode for BrowserLoginCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BrowserLoginCodesFull => "browser_login_codes_full",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantsFollowError {
    FollowLimitReached,
}
impl ErrorCode for GrantsFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationShareError {
    CapabilitiesRefused(shapes::ConversationCapabilitiesRefusedDetails),
    ConversationDeleted,
    ConversationNotFound,
    ConversationStorageUnavailable,
    ConversationsNotConfigured,
    ShareGrantChanged,
    ShareTargetNotPaired,
}
impl ErrorCode for ConversationShareError {
    fn code(&self) -> &'static str {
        match self {
            Self::CapabilitiesRefused(_) => "capabilities_refused",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ShareGrantChanged => "share_grant_changed",
            Self::ShareTargetNotPaired => "share_target_not_paired",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::CapabilitiesRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationUnshareError {
    ConversationDeleted,
    ConversationNotFound,
    ConversationStorageUnavailable,
    ConversationsNotConfigured,
    ShareGrantChanged,
}
impl ErrorCode for ConversationUnshareError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ShareGrantChanged => "share_grant_changed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationSharesError {
    ConversationDeleted,
    ConversationNotFound,
    ConversationStorageUnavailable,
    ConversationsNotConfigured,
}
impl ErrorCode for ConversationSharesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationsNotConfigured => "conversations_not_configured",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryShareError {
    DirectoryUnavailable,
    NotAFile,
    NotFound,
    RequestConflict,
    ShareTargetNotPaired,
    Unsupported,
}
impl ErrorCode for DirectoryShareError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DirectoryUnavailable => "directory_unavailable",
            Self::NotAFile => "not_a_file",
            Self::NotFound => "not_found",
            Self::RequestConflict => "request_conflict",
            Self::ShareTargetNotPaired => "share_target_not_paired",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryRevokeError {
    DirectoryUnavailable,
    RequestConflict,
    ShareTargetNotPaired,
}
impl ErrorCode for DirectoryRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DirectoryUnavailable => "directory_unavailable",
            Self::RequestConflict => "request_conflict",
            Self::ShareTargetNotPaired => "share_target_not_paired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryGrantsError {
    DirectoryUnavailable,
}
impl ErrorCode for DirectoryGrantsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DirectoryUnavailable => "directory_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerTransferError {
    ChannelHoldsIssues,
    ChannelRequestConflict,
    ChannelStorageUnavailable,
    ConversationsNotConfigured,
    OwnerRequired,
    ProfileNotUsable,
}
impl ErrorCode for OwnerTransferError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ChannelHoldsIssues => "channel_holds_issues",
            Self::ChannelRequestConflict => "channel_request_conflict",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
}
impl ReadBack for OwnerTransferError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "channel_holds_issues" => Some(Self::ChannelHoldsIssues),
            "channel_request_conflict" => Some(Self::ChannelRequestConflict),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerChoicesError {}
impl ErrorCode for OwnerChoicesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerPeopleError {}
impl ErrorCode for OwnerPeopleError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareGrantError {
    ShareNotFound,
    ShareSubjectNotFound,
    ShareChanged,
    ShareCapacity,
    ShareStoreUnavailable,
}
impl ErrorCode for ShareGrantError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
            Self::ShareSubjectNotFound => "share_subject_not_found",
            Self::ShareChanged => "share_changed",
            Self::ShareCapacity => "share_capacity",
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareRevokeError {
    ShareNotFound,
    ShareChanged,
    ShareStoreUnavailable,
}
impl ErrorCode for ShareRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
            Self::ShareChanged => "share_changed",
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareListError {
    ShareNotFound,
    ShareStoreUnavailable,
}
impl ErrorCode for ShareListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareReceivedError {
    ShareStoreUnavailable,
}
impl ErrorCode for ShareReceivedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareChatsError {
    ShareStoreUnavailable,
}
impl ErrorCode for ShareChatsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareCandidatesError {
    ShareStoreUnavailable,
}
impl ErrorCode for ShareCandidatesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareStoreUnavailable => "share_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgKeysError {}
impl ErrorCode for OrgKeysError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgAttestGatewayError {
    GatewayProofInvalid,
    NotAMember,
    OfferCapacity,
    OrgUnavailable,
}
impl ErrorCode for OrgAttestGatewayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GatewayProofInvalid => "gateway_proof_invalid",
            Self::NotAMember => "not_a_member",
            Self::OfferCapacity => "offer_capacity",
            Self::OrgUnavailable => "org_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgAttestSessionError {
    NoOffer,
    NotAMember,
    OfferCapacity,
    OrgUnavailable,
}
impl ErrorCode for OrgAttestSessionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NoOffer => "no_offer",
            Self::NotAMember => "not_a_member",
            Self::OfferCapacity => "offer_capacity",
            Self::OrgUnavailable => "org_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOfferError {
    NotAMember,
    NotRegistered,
    OfferCapacity,
    OrgUnavailable,
    SubjectNotFound,
}
impl ErrorCode for ShareOfferError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
            Self::NotRegistered => "not_registered",
            Self::OfferCapacity => "offer_capacity",
            Self::OrgUnavailable => "org_unavailable",
            Self::SubjectNotFound => "subject_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOfferRevokeError {
    NotAMember,
    OfferCapacity,
    OfferNotFound,
    OrgUnavailable,
}
impl ErrorCode for ShareOfferRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
            Self::OfferCapacity => "offer_capacity",
            Self::OfferNotFound => "offer_not_found",
            Self::OrgUnavailable => "org_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOffersError {
    NotAMember,
    OrgUnavailable,
}
impl ErrorCode for ShareOffersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
            Self::OrgUnavailable => "org_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgLinkError {
    OrgLinkChanged,
    OrgLinkUnavailable,
    OrgMismatch,
    PersonMismatch,
    StatementBadSignature,
    StatementExpired,
    StatementMalformed,
    StatementNotYetValid,
    StatementOlder,
    StatementOtherGateway,
    StatementOtherKey,
    StatementOtherOrganization,
    StatementTooLong,
    StatementUnknownSigner,
    StatementWrongKind,
}
impl ErrorCode for OrgLinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgLinkChanged => "org_link_changed",
            Self::OrgLinkUnavailable => "org_link_unavailable",
            Self::OrgMismatch => "org_mismatch",
            Self::PersonMismatch => "person_mismatch",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementExpired => "statement_expired",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementOlder => "statement_older",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementWrongKind => "statement_wrong_kind",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgGatewayProofError {
    OrgLinkUnavailable,
    OrgMismatch,
    PersonMismatch,
}
impl ErrorCode for OrgGatewayProofError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgLinkUnavailable => "org_link_unavailable",
            Self::OrgMismatch => "org_mismatch",
            Self::PersonMismatch => "person_mismatch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgUnlinkError {
    OrgLinkUnavailable,
}
impl ErrorCode for OrgUnlinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgLinkUnavailable => "org_link_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseStatusError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
}
impl ErrorCode for EnterpriseStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseLeaveError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseOfOne,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterprisePublicationTooLarge,
}
impl ErrorCode for EnterpriseLeaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseOfOne => "enterprise_of_one",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterprisePublicationTooLarge => "enterprise_publication_too_large",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseInspectInviteError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    InviteTokenInvalid,
}
impl ErrorCode for EnterpriseInspectInviteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::InviteTokenInvalid => "invite_token_invalid",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseJoinError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    InviteTokenInvalid,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
}
impl ErrorCode for EnterpriseJoinError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::InviteTokenInvalid => "invite_token_invalid",
            Self::EnterpriseRefused(_) => "enterprise_refused",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseRepinError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    InviteTokenInvalid,
}
impl ErrorCode for EnterpriseRepinError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::InviteTokenInvalid => "invite_token_invalid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseInvitesError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
}
impl ErrorCode for EnterpriseInvitesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterprisePrepareAdminError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
}
impl ErrorCode for EnterprisePrepareAdminError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseInviteError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseInviteError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseWithdrawInviteError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseWithdrawInviteError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseRemoveOrgError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRemoveOrgError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseSetPolicyError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSetPolicyError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseSetIdentityError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSetIdentityError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseAdminsSetError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseAdminsSetError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterprisePersonRenameError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterprisePersonRenameError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterprisePersonSuspendError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterprisePersonSuspendError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterprisePersonRemoveError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterprisePersonRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterprisePersonRestoreError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterprisePersonRestoreError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterprisePeopleError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
}
impl ErrorCode for EnterprisePeopleError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::EnterpriseRefused(_) => "enterprise_refused",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgPolicyGetError {
    OrgPolicyUnavailable,
}
impl ErrorCode for OrgPolicyGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgPolicyUnavailable => "org_policy_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgPolicySetError {
    OrgPolicyUnavailable,
    OrgPolicyCapacity,
}
impl ErrorCode for OrgPolicySetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgPolicyUnavailable => "org_policy_unavailable",
            Self::OrgPolicyCapacity => "org_policy_capacity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectorySearchError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    DirectoryViewTooOld,
    DirectoryCursorStale,
}
impl ErrorCode for DirectorySearchError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::DirectoryViewTooOld => "directory_view_too_old",
            Self::DirectoryCursorStale => "directory_cursor_stale",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryTeamsError {
    EnterpriseNotConfigured,
    EnterpriseUnavailable,
    DirectoryViewTooOld,
}
impl ErrorCode for DirectoryTeamsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::EnterpriseNotConfigured => "enterprise_not_configured",
            Self::EnterpriseUnavailable => "enterprise_unavailable",
            Self::DirectoryViewTooOld => "directory_view_too_old",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgLinkStatusError {
    OrgLinkUnavailable,
}
impl ErrorCode for OrgLinkStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrgLinkUnavailable => "org_link_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestRefreshError {
    GuestSessionEnded,
    NotAGuest,
    StatementBadSignature,
    StatementExpired,
    StatementMalformed,
    StatementNotYetValid,
    StatementOlder,
    StatementOtherGateway,
    StatementOtherKey,
    StatementOtherOrganization,
    StatementTooLong,
    StatementUnknownSigner,
    StatementWrongKind,
}
impl ErrorCode for GuestRefreshError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestSessionEnded => "guest_session_ended",
            Self::NotAGuest => "not_a_guest",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementExpired => "statement_expired",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementOlder => "statement_older",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementWrongKind => "statement_wrong_kind",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestKeyError {
    GuestUnavailable,
    OrgNotLinked,
}
impl ErrorCode for GuestKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestUnavailable => "guest_unavailable",
            Self::OrgNotLinked => "org_not_linked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestDialError {
    GuestCapacity,
    GuestUnavailable,
    OrgNotLinked,
    StatementBadSignature,
    StatementExpired,
    StatementMalformed,
    StatementNotYetValid,
    StatementOtherGateway,
    StatementOtherKey,
    StatementOtherOrganization,
    StatementTooLong,
    StatementUnknownSigner,
    StatementWrongKind,
}
impl ErrorCode for GuestDialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestCapacity => "guest_capacity",
            Self::GuestUnavailable => "guest_unavailable",
            Self::OrgNotLinked => "org_not_linked",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementExpired => "statement_expired",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementWrongKind => "statement_wrong_kind",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestHangUpError {
    GuestUnavailable,
    OrgNotLinked,
}
impl ErrorCode for GuestHangUpError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestUnavailable => "guest_unavailable",
            Self::OrgNotLinked => "org_not_linked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitorStatementError {
    NotActiveMember,
    NotPersonSession,
    SharingInOff,
    TargetHasNoOrigin,
    TargetNotJoined,
    ViewTooOld,
}
impl ErrorCode for VisitorStatementError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotActiveMember => "not_active_member",
            Self::NotPersonSession => "not_person_session",
            Self::SharingInOff => "sharing_in_off",
            Self::TargetHasNoOrigin => "target_has_no_origin",
            Self::TargetNotJoined => "target_not_joined",
            Self::ViewTooOld => "view_too_old",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileListError {
    ProfileStoreUnavailable,
}
impl ErrorCode for ProfileListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSaveError {
    ProfileNotFound,
    ProfileOwnerNotFound,
    ProfileAgentUnsupported,
    ProfileModelUnknown,
    ProfileCapacity,
    ProfileStoreUnavailable,
    ProfileForbidden,
}
impl ErrorCode for ProfileSaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileOwnerNotFound => "profile_owner_not_found",
            Self::ProfileAgentUnsupported => "profile_agent_unsupported",
            Self::ProfileModelUnknown => "profile_model_unknown",
            Self::ProfileCapacity => "profile_capacity",
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
            Self::ProfileForbidden => "profile_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileRemoveError {
    ProfileNotFound,
    ProfileInUse,
    ProfileStoreUnavailable,
    ProfileForbidden,
}
impl ErrorCode for ProfileRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileInUse => "profile_in_use",
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
            Self::ProfileForbidden => "profile_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileAttachConnectorError {
    ProfileNotFound,
    ConnectorNotFound,
    ConnectorNotAttachable,
    ProfileCapacity,
    ProfileStoreUnavailable,
    ProfileForbidden,
}
impl ErrorCode for ProfileAttachConnectorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorNotAttachable => "connector_not_attachable",
            Self::ProfileCapacity => "profile_capacity",
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
            Self::ProfileForbidden => "profile_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileDetachConnectorError {
    ProfileNotFound,
    ProfileStoreUnavailable,
    ProfileForbidden,
}
impl ErrorCode for ProfileDetachConnectorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileStoreUnavailable => "profile_store_unavailable",
            Self::ProfileForbidden => "profile_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorListError {
    ConnectorStoreUnavailable,
}
impl ErrorCode for ConnectorListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorCreateError {
    ConnectorNotFound,
    ConnectorOwnerNotFound,
    ConnectorUrlInvalid,
    ConnectorCapacity,
    ConnectorStoreUnavailable,
    ConnectorForbidden,
    GithubAppNotRegistered,
    GithubAppUnavailable,
    GithubInstallationUnknown,
}
impl ErrorCode for ConnectorCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorOwnerNotFound => "connector_owner_not_found",
            Self::ConnectorUrlInvalid => "connector_url_invalid",
            Self::ConnectorCapacity => "connector_capacity",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
            Self::GithubAppNotRegistered => "github_app_not_registered",
            Self::GithubAppUnavailable => "github_app_unavailable",
            Self::GithubInstallationUnknown => "github_installation_unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorRemoveError {
    ConnectorNotFound,
    ConnectorInUse,
    ConnectorStoreUnavailable,
    ConnectorForbidden,
}
impl ErrorCode for ConnectorRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorInUse => "connector_in_use",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorAuthorizeError {
    ConnectorNotFound,
    ConnectorRegistrationUnsupported,
    ConnectorDiscoveryFailed,
    ConnectorCapacity,
    ConnectorStoreUnavailable,
    ConnectorForbidden,
}
impl ErrorCode for ConnectorAuthorizeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorRegistrationUnsupported => "connector_registration_unsupported",
            Self::ConnectorDiscoveryFailed => "connector_discovery_failed",
            Self::ConnectorCapacity => "connector_capacity",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorRevokeError {
    ConnectorNotFound,
    ConnectorStoreUnavailable,
    ConnectorForbidden,
}
impl ErrorCode for ConnectorRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAppReadError {
    ConnectorStoreUnavailable,
    ConnectorForbidden,
    GithubAppUnavailable,
}
impl ErrorCode for GithubAppReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
            Self::GithubAppUnavailable => "github_app_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAppRegisterError {
    ConnectorStoreUnavailable,
    ConnectorForbidden,
    GithubAppUnavailable,
}
impl ErrorCode for GithubAppRegisterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorStoreUnavailable => "connector_store_unavailable",
            Self::ConnectorForbidden => "connector_forbidden",
            Self::GithubAppUnavailable => "github_app_unavailable",
        }
    }
}
pub struct CredentialIssue;
impl Method for CredentialIssue {
    const NAME: &'static str = names::CREDENTIAL_ISSUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::CredentialIssueParams;
    type Answer = CredentialIssueAnswer;
    type Error = CredentialIssueError;
}
pub struct CredentialIssueWindow;
impl Method for CredentialIssueWindow {
    const NAME: &'static str = names::CREDENTIAL_ISSUE_WINDOW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialIssueWindowParams;
    type Answer = shapes::IssuedCredentialResult;
    type Error = CredentialIssueWindowError;
}
pub struct CredentialList;
impl Method for CredentialList {
    const NAME: &'static str = names::CREDENTIAL_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialListParams;
    type Answer = shapes::CredentialListResult;
    type Error = CredentialListError;
}
pub struct CredentialRevoke;
impl Method for CredentialRevoke {
    const NAME: &'static str = names::CREDENTIAL_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialRevokeParams;
    type Answer = shapes::CredentialRevokeResult;
    type Error = CredentialRevokeError;
}
pub struct GroupList;
impl Method for GroupList {
    const NAME: &'static str = names::GROUP_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GroupListResult;
    type Error = GroupListError;
}
pub struct GroupMembers;
impl Method for GroupMembers {
    const NAME: &'static str = names::GROUP_MEMBERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMembersParams;
    type Answer = shapes::GroupMembersResult;
    type Error = GroupMembersError;
}
pub struct GroupCreate;
impl Method for GroupCreate {
    const NAME: &'static str = names::GROUP_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupCreateParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupCreateError;
}
pub struct PersonRename;
impl Method for PersonRename {
    const NAME: &'static str = names::PERSON_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonRenameParams;
    type Answer = shapes::PersonRenameResult;
    type Error = PersonRenameError;
}
pub struct PersonMembership;
impl Method for PersonMembership {
    const NAME: &'static str = names::PERSON_MEMBERSHIP;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PersonMembershipResult;
    type Error = PersonMembershipError;
}
pub struct PersonInvite;
impl Method for PersonInvite {
    const NAME: &'static str = names::PERSON_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonInviteParams;
    type Answer = shapes::PersonInviteResult;
    type Error = PersonInviteError;
}
pub struct PersonInvites;
impl Method for PersonInvites {
    const NAME: &'static str = names::PERSON_INVITES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonInvitesParams;
    type Answer = shapes::PersonInvitesResult;
    type Error = PersonInvitesError;
}
pub struct PersonWithdrawInvite;
impl Method for PersonWithdrawInvite {
    const NAME: &'static str = names::PERSON_WITHDRAW_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonWithdrawInviteParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PersonWithdrawInviteError;
}
pub struct PersonRemove;
impl Method for PersonRemove {
    const NAME: &'static str = names::PERSON_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonRemoveParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PersonRemoveError;
}
pub struct PersonRestore;
impl Method for PersonRestore {
    const NAME: &'static str = names::PERSON_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonRestoreParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PersonRestoreError;
}
pub struct PersonSetRole;
impl Method for PersonSetRole {
    const NAME: &'static str = names::PERSON_SET_ROLE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PersonSetRoleParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PersonSetRoleError;
}
pub struct GroupRename;
impl Method for GroupRename {
    const NAME: &'static str = names::GROUP_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupRenameParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupRenameError;
}
pub struct GroupMove;
impl Method for GroupMove {
    const NAME: &'static str = names::GROUP_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMoveParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupMoveError;
}
pub struct GroupDelete;
impl Method for GroupDelete {
    const NAME: &'static str = names::GROUP_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupDeleteParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupDeleteError;
}
pub struct GroupAddMember;
impl Method for GroupAddMember {
    const NAME: &'static str = names::GROUP_ADD_MEMBER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMemberParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupAddMemberError;
}
pub struct GroupRemoveMember;
impl Method for GroupRemoveMember {
    const NAME: &'static str = names::GROUP_REMOVE_MEMBER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMemberParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupRemoveMemberError;
}
pub struct BrowserLoginCode;
impl Method for BrowserLoginCode {
    const NAME: &'static str = names::BROWSER_LOGIN_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BrowserLoginCodeResult;
    type Error = BrowserLoginCodeError;
}
pub struct GrantsFollow;
impl Method for GrantsFollow {
    const NAME: &'static str = names::GRANTS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GrantsFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = GrantsFollowError;
}
pub struct ConversationShare;
impl Method for ConversationShare {
    const NAME: &'static str = names::CONVERSATION_SHARE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationShareParams;
    type Answer = shapes::ConversationShareResult;
    type Error = ConversationShareError;
}
pub struct ConversationUnshare;
impl Method for ConversationUnshare {
    const NAME: &'static str = names::CONVERSATION_UNSHARE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationUnshareParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationUnshareError;
}
pub struct ConversationShares;
impl Method for ConversationShares {
    const NAME: &'static str = names::CONVERSATION_SHARES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationSharesParams;
    type Answer = shapes::ConversationSharesResult;
    type Error = ConversationSharesError;
}
pub struct DirectoryShare;
impl Method for DirectoryShare {
    const NAME: &'static str = names::DIRECTORY_SHARE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DirectoryShareParams;
    type Answer = shapes::DirectoryShareResult;
    type Error = DirectoryShareError;
}
pub struct DirectoryRevoke;
impl Method for DirectoryRevoke {
    const NAME: &'static str = names::DIRECTORY_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DirectoryRevokeParams;
    type Answer = shapes::DirectoryRevokeResult;
    type Error = DirectoryRevokeError;
}
pub struct DirectoryGrants;
impl Method for DirectoryGrants {
    const NAME: &'static str = names::DIRECTORY_GRANTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DirectoryGrantsParams;
    type Answer = shapes::DirectoryGrantsResult;
    type Error = DirectoryGrantsError;
}
pub struct OwnerTransfer;
impl Method for OwnerTransfer {
    const NAME: &'static str = names::OWNER_TRANSFER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OwnerTransferParams;
    type Answer = shapes::OwnerTransferResult;
    type Error = OwnerTransferError;
}
pub struct OwnerChoices;
impl Method for OwnerChoices {
    const NAME: &'static str = names::OWNER_CHOICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OwnerChoicesResult;
    type Error = OwnerChoicesError;
}
pub struct OwnerPeople;
impl Method for OwnerPeople {
    const NAME: &'static str = names::OWNER_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OwnerPeopleParams;
    type Answer = shapes::OwnerPeopleResult;
    type Error = OwnerPeopleError;
}
pub struct ShareGrant;
impl Method for ShareGrant {
    const NAME: &'static str = names::SHARE_GRANT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareGrantParams;
    type Answer = shapes::ShareChangeResult;
    type Error = ShareGrantError;
}
pub struct ShareRevoke;
impl Method for ShareRevoke {
    const NAME: &'static str = names::SHARE_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareRevokeParams;
    type Answer = shapes::ShareChangeResult;
    type Error = ShareRevokeError;
}
pub struct ShareList;
impl Method for ShareList {
    const NAME: &'static str = names::SHARE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareListParams;
    type Answer = shapes::ShareListResult;
    type Error = ShareListError;
}
pub struct ShareReceived;
impl Method for ShareReceived {
    const NAME: &'static str = names::SHARE_RECEIVED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareReceivedParams;
    type Answer = shapes::ShareReceivedResult;
    type Error = ShareReceivedError;
}
pub struct ShareChats;
impl Method for ShareChats {
    const NAME: &'static str = names::SHARE_CHATS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareChatsParams;
    type Answer = shapes::ShareChatsResult;
    type Error = ShareChatsError;
}
pub struct ShareCandidates;
impl Method for ShareCandidates {
    const NAME: &'static str = names::SHARE_CANDIDATES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareCandidatesParams;
    type Answer = shapes::ShareCandidatesResult;
    type Error = ShareCandidatesError;
}
pub struct OrgKeys;
impl Method for OrgKeys {
    const NAME: &'static str = names::ORG_KEYS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrgKeysResult;
    type Error = OrgKeysError;
}
pub struct OrgAttestGateway;
impl Method for OrgAttestGateway {
    const NAME: &'static str = names::ORG_ATTEST_GATEWAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrgAttestGatewayParams;
    type Answer = shapes::OrgStatementResult;
    type Error = OrgAttestGatewayError;
}
pub struct OrgAttestSession;
impl Method for OrgAttestSession {
    const NAME: &'static str = names::ORG_ATTEST_SESSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrgAttestSessionParams;
    type Answer = shapes::OrgStatementResult;
    type Error = OrgAttestSessionError;
}
pub struct ShareOffer;
impl Method for ShareOffer {
    const NAME: &'static str = names::SHARE_OFFER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOfferParams;
    type Answer = shapes::ShareOfferResult;
    type Error = ShareOfferError;
}
pub struct ShareOfferRevoke;
impl Method for ShareOfferRevoke {
    const NAME: &'static str = names::SHARE_OFFER_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOfferRevokeParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ShareOfferRevokeError;
}
pub struct ShareOffers;
impl Method for ShareOffers {
    const NAME: &'static str = names::SHARE_OFFERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOffersParams;
    type Answer = shapes::ShareOffersResult;
    type Error = ShareOffersError;
}
pub struct OrgLink;
impl Method for OrgLink {
    const NAME: &'static str = names::ORG_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrgLinkParams;
    type Answer = shapes::OrgLinkStatusResult;
    type Error = OrgLinkError;
}
pub struct OrgGatewayProof;
impl Method for OrgGatewayProof {
    const NAME: &'static str = names::ORG_GATEWAY_PROOF;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrgGatewayProofParams;
    type Answer = shapes::OrgGatewayProofResult;
    type Error = OrgGatewayProofError;
}
pub struct OrgUnlink;
impl Method for OrgUnlink {
    const NAME: &'static str = names::ORG_UNLINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrgUnlinkResult;
    type Error = OrgUnlinkError;
}
pub struct EnterpriseStatus;
impl Method for EnterpriseStatus {
    const NAME: &'static str = names::ENTERPRISE_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseStatusResult;
    type Error = EnterpriseStatusError;
}
pub struct EnterpriseLeave;
impl Method for EnterpriseLeave {
    const NAME: &'static str = names::ENTERPRISE_LEAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseLeaveResult;
    type Error = EnterpriseLeaveError;
}
pub struct EnterpriseInspectInvite;
impl Method for EnterpriseInspectInvite {
    const NAME: &'static str = names::ENTERPRISE_INSPECT_INVITE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseTokenParams;
    type Answer = shapes::EnterpriseInspectInviteResult;
    type Error = EnterpriseInspectInviteError;
}
pub struct EnterpriseJoin;
impl Method for EnterpriseJoin {
    const NAME: &'static str = names::ENTERPRISE_JOIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::EnterpriseTokenParams;
    type Answer = shapes::EnterpriseJoinResult;
    type Error = EnterpriseJoinError;
}
pub struct EnterpriseRepin;
impl Method for EnterpriseRepin {
    const NAME: &'static str = names::ENTERPRISE_REPIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::EnterpriseTokenParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRepinError;
}
pub struct EnterpriseInvites;
impl Method for EnterpriseInvites {
    const NAME: &'static str = names::ENTERPRISE_INVITES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseInvitesResult;
    type Error = EnterpriseInvitesError;
}
pub struct EnterprisePrepareAdmin;
impl Method for EnterprisePrepareAdmin {
    const NAME: &'static str = names::ENTERPRISE_PREPARE_ADMIN;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePrepareAdminParams;
    type Answer = shapes::EnterprisePrepareAdminResult;
    type Error = EnterprisePrepareAdminError;
}
pub struct EnterpriseInvite;
impl Method for EnterpriseInvite {
    const NAME: &'static str = names::ENTERPRISE_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseInviteParams;
    type Answer = shapes::EnterpriseInviteResult;
    type Error = EnterpriseInviteError;
}
pub struct EnterpriseWithdrawInvite;
impl Method for EnterpriseWithdrawInvite {
    const NAME: &'static str = names::ENTERPRISE_WITHDRAW_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseWithdrawInviteParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseWithdrawInviteError;
}
pub struct EnterpriseRemoveOrg;
impl Method for EnterpriseRemoveOrg {
    const NAME: &'static str = names::ENTERPRISE_REMOVE_ORG;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseRemoveOrgParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRemoveOrgError;
}
pub struct EnterpriseSetPolicy;
impl Method for EnterpriseSetPolicy {
    const NAME: &'static str = names::ENTERPRISE_SET_POLICY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseSetPolicyParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseSetPolicyError;
}
pub struct EnterpriseSetIdentity;
impl Method for EnterpriseSetIdentity {
    const NAME: &'static str = names::ENTERPRISE_SET_IDENTITY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseSetIdentityParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseSetIdentityError;
}
pub struct EnterpriseAdminsSet;
impl Method for EnterpriseAdminsSet {
    const NAME: &'static str = names::ENTERPRISE_ADMINS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseAdminsSetParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseAdminsSetError;
}
pub struct EnterprisePersonRename;
impl Method for EnterprisePersonRename {
    const NAME: &'static str = names::ENTERPRISE_PERSON_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonRenameParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterprisePersonRenameError;
}
pub struct EnterprisePersonSuspend;
impl Method for EnterprisePersonSuspend {
    const NAME: &'static str = names::ENTERPRISE_PERSON_SUSPEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterprisePersonSuspendError;
}
pub struct EnterprisePersonRemove;
impl Method for EnterprisePersonRemove {
    const NAME: &'static str = names::ENTERPRISE_PERSON_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterprisePersonRemoveError;
}
pub struct EnterprisePersonRestore;
impl Method for EnterprisePersonRestore {
    const NAME: &'static str = names::ENTERPRISE_PERSON_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterprisePersonRestoreError;
}
pub struct EnterprisePeople;
impl Method for EnterprisePeople {
    const NAME: &'static str = names::ENTERPRISE_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePeopleParams;
    type Answer = shapes::EnterprisePeopleResult;
    type Error = EnterprisePeopleError;
}
pub struct OrgPolicyGet;
impl Method for OrgPolicyGet {
    const NAME: &'static str = names::ORG_POLICY_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrgPolicyGetResult;
    type Error = OrgPolicyGetError;
}
pub struct OrgPolicySet;
impl Method for OrgPolicySet {
    const NAME: &'static str = names::ORG_POLICY_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrgPolicySetParams;
    type Answer = shapes::OrgPolicySetResult;
    type Error = OrgPolicySetError;
}
pub struct DirectorySearch;
impl Method for DirectorySearch {
    const NAME: &'static str = names::DIRECTORY_SEARCH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DirectorySearchParams;
    type Answer = shapes::DirectorySearchResult;
    type Error = DirectorySearchError;
}
pub struct DirectoryTeams;
impl Method for DirectoryTeams {
    const NAME: &'static str = names::DIRECTORY_TEAMS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DirectoryTeamsParams;
    type Answer = shapes::DirectoryTeamsResult;
    type Error = DirectoryTeamsError;
}
pub struct OrgLinkStatus;
impl Method for OrgLinkStatus {
    const NAME: &'static str = names::ORG_LINK_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrgLinkStatusResult;
    type Error = OrgLinkStatusError;
}
pub struct GuestRefresh;
impl Method for GuestRefresh {
    const NAME: &'static str = names::GUEST_REFRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestRefreshParams;
    type Answer = shapes::GuestRefreshResult;
    type Error = GuestRefreshError;
}
pub struct GuestKey;
impl Method for GuestKey {
    const NAME: &'static str = names::GUEST_KEY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GuestKeyResult;
    type Error = GuestKeyError;
}
pub struct GuestDial;
impl Method for GuestDial {
    const NAME: &'static str = names::GUEST_DIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestDialParams;
    type Answer = shapes::GuestDialResult;
    type Error = GuestDialError;
}
pub struct GuestHangUp;
impl Method for GuestHangUp {
    const NAME: &'static str = names::GUEST_HANG_UP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestHangUpParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = GuestHangUpError;
}
pub struct VisitorStatement;
impl Method for VisitorStatement {
    const NAME: &'static str = names::VISITOR_STATEMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.visit");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VisitorStatementParams;
    type Answer = shapes::VisitorStatementResult;
    type Error = VisitorStatementError;
}
pub struct ProfileList;
impl Method for ProfileList {
    const NAME: &'static str = names::PROFILE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileListParams;
    type Answer = shapes::ProfileListResult;
    type Error = ProfileListError;
}
pub struct ProfileSave;
impl Method for ProfileSave {
    const NAME: &'static str = names::PROFILE_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileSaveParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = ProfileSaveError;
}
pub struct ProfileRemove;
impl Method for ProfileRemove {
    const NAME: &'static str = names::PROFILE_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileRemoveParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = ProfileRemoveError;
}
pub struct ProfileAttachConnector;
impl Method for ProfileAttachConnector {
    const NAME: &'static str = names::PROFILE_ATTACH_CONNECTOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileConnectorParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = ProfileAttachConnectorError;
}
pub struct ProfileDetachConnector;
impl Method for ProfileDetachConnector {
    const NAME: &'static str = names::PROFILE_DETACH_CONNECTOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileConnectorParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = ProfileDetachConnectorError;
}
pub struct ConnectorList;
impl Method for ConnectorList {
    const NAME: &'static str = names::CONNECTOR_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConnectorListParams;
    type Answer = shapes::ConnectorListResult;
    type Error = ConnectorListError;
}
pub struct ConnectorCreate;
impl Method for ConnectorCreate {
    const NAME: &'static str = names::CONNECTOR_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorCreateParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorCreateError;
}
pub struct ConnectorRemove;
impl Method for ConnectorRemove {
    const NAME: &'static str = names::CONNECTOR_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorRemoveError;
}
pub struct ConnectorAuthorize;
impl Method for ConnectorAuthorize {
    const NAME: &'static str = names::CONNECTOR_AUTHORIZE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorAuthorizeResult;
    type Error = ConnectorAuthorizeError;
}
pub struct ConnectorRevoke;
impl Method for ConnectorRevoke {
    const NAME: &'static str = names::CONNECTOR_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorRevokeError;
}
pub struct GithubAppRead;
impl Method for GithubAppRead {
    const NAME: &'static str = names::GITHUB_APP_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GithubAppReadParams;
    type Answer = shapes::GithubAppReadResult;
    type Error = GithubAppReadError;
}
pub struct GithubAppRegister;
impl Method for GithubAppRegister {
    const NAME: &'static str = names::GITHUB_APP_REGISTER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GithubAppRegisterParams;
    type Answer = shapes::GithubAppRegisterResult;
    type Error = GithubAppRegisterError;
}
