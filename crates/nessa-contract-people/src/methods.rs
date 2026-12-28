#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde::Serialize;
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const CREDENTIALS_ISSUE: &str = "credentials.issue";
    pub const CREDENTIALS_ISSUE_FOR_WINDOW: &str = "credentials.issueForWindow";
    pub const CREDENTIALS_LIST: &str = "credentials.list";
    pub const CREDENTIALS_REVOKE: &str = "credentials.revoke";
    pub const GROUPS_LIST: &str = "groups.list";
    pub const GROUPS_LIST_MEMBERS: &str = "groups.listMembers";
    pub const GROUPS_CREATE: &str = "groups.create";
    pub const PEOPLE_RENAME: &str = "people.rename";
    pub const ORGANIZATION_GET_MEMBERSHIP_SOURCE: &str = "organization.getMembershipSource";
    pub const INVITES_CREATE: &str = "invites.create";
    pub const INVITES_LIST: &str = "invites.list";
    pub const INVITES_REVOKE: &str = "invites.revoke";
    pub const PEOPLE_REMOVE: &str = "people.remove";
    pub const PEOPLE_RESTORE: &str = "people.restore";
    pub const PEOPLE_SET_ROLE: &str = "people.setRole";
    pub const GROUPS_RENAME: &str = "groups.rename";
    pub const GROUPS_MOVE: &str = "groups.move";
    pub const GROUPS_DELETE: &str = "groups.delete";
    pub const GROUPS_ADD_MEMBER: &str = "groups.addMember";
    pub const GROUPS_REMOVE_MEMBER: &str = "groups.removeMember";
    pub const CREDENTIALS_CREATE_LOGIN_CODE: &str = "credentials.createLoginCode";
    pub const GRANTS_FOLLOW: &str = "grants.follow";
    pub const GRANTS_SET: &str = "grants.set";
    pub const GRANTS_REVOKE: &str = "grants.revoke";
    pub const GRANTS_LIST: &str = "grants.list";
    pub const LINKED_FOLDERS_ADD: &str = "linkedFolders.add";
    pub const LINKED_FOLDERS_REMOVE: &str = "linkedFolders.remove";
    pub const LINKED_FOLDERS_LIST: &str = "linkedFolders.list";
    pub const FOLDER_ASKS_ANSWER: &str = "folderAsks.answer";
    pub const FOLDER_GRANTS_SET: &str = "folderGrants.set";
    pub const FOLDER_GRANTS_REVOKE: &str = "folderGrants.revoke";
    pub const FOLDER_GRANTS_LIST: &str = "folderGrants.list";
    pub const OWNERS_SET: &str = "owners.set";
    pub const OWNERS_LIST: &str = "owners.list";
    pub const OWNERS_LIST_PEOPLE: &str = "owners.listPeople";
    pub const SHARES_SET: &str = "shares.set";
    pub const SHARES_REVOKE: &str = "shares.revoke";
    pub const SHARES_LIST: &str = "shares.list";
    pub const SHARES_LIST_RECEIVED: &str = "shares.listReceived";
    pub const SHARES_LIST_SESSIONS: &str = "shares.listSessions";
    pub const SHARES_GET_CANDIDATES: &str = "shares.getCandidates";
    pub const ORGANIZATION_LIST_KEYS: &str = "organization.listKeys";
    pub const ORGANIZATION_ATTEST_GATEWAY: &str = "organization.attestGateway";
    pub const ORGANIZATION_ATTEST_GUEST: &str = "organization.attestGuest";
    pub const SHARE_OFFERS_CREATE: &str = "shareOffers.create";
    pub const SHARE_OFFERS_REVOKE: &str = "shareOffers.revoke";
    pub const SHARE_OFFERS_LIST: &str = "shareOffers.list";
    pub const ORGANIZATION_LINK: &str = "organization.link";
    pub const ORGANIZATION_PROVE_GATEWAY: &str = "organization.proveGateway";
    pub const ORGANIZATION_UNLINK: &str = "organization.unlink";
    pub const ENTERPRISE_GET: &str = "enterprise.get";
    pub const ENTERPRISE_LEAVE: &str = "enterprise.leave";
    pub const ENTERPRISE_GET_INVITE: &str = "enterprise.getInvite";
    pub const ENTERPRISE_GET_WAITING_INVITE: &str = "enterprise.getWaitingInvite";
    pub const ENTERPRISE_JOIN: &str = "enterprise.join";
    pub const ENTERPRISE_RENEW_LINK: &str = "enterprise.renewLink";
    pub const ENTERPRISE_LIST_INVITES: &str = "enterprise.listInvites";
    pub const ENTERPRISE_LIST_ADMINS: &str = "enterprise.listAdmins";
    pub const ENTERPRISE_PREPARE_CHANGE: &str = "enterprise.prepareChange";
    pub const ENTERPRISE_CREATE_INVITE: &str = "enterprise.createInvite";
    pub const ENTERPRISE_REVOKE_INVITE: &str = "enterprise.revokeInvite";
    pub const ENTERPRISE_REMOVE_ORGANIZATION: &str = "enterprise.removeOrganization";
    pub const ENTERPRISE_SET_POLICY: &str = "enterprise.setPolicy";
    pub const ENTERPRISE_SET_IDENTITY: &str = "enterprise.setIdentity";
    pub const ENTERPRISE_SET_ADMINS: &str = "enterprise.setAdmins";
    pub const ENTERPRISE_RENAME_PERSON: &str = "enterprise.renamePerson";
    pub const ENTERPRISE_SUSPEND_PERSON: &str = "enterprise.suspendPerson";
    pub const ENTERPRISE_REMOVE_PERSON: &str = "enterprise.removePerson";
    pub const ENTERPRISE_RESTORE_PERSON: &str = "enterprise.restorePerson";
    pub const ENTERPRISE_LIST_PEOPLE: &str = "enterprise.listPeople";
    pub const ORGANIZATION_GET_POLICY: &str = "organization.getPolicy";
    pub const ORGANIZATION_SET_POLICY: &str = "organization.setPolicy";
    pub const ENTERPRISE_SEARCH_PEOPLE: &str = "enterprise.searchPeople";
    pub const ENTERPRISE_LIST_TEAMS: &str = "enterprise.listTeams";
    pub const ORGANIZATION_GET_LINK: &str = "organization.getLink";
    pub const GUESTS_REFRESH: &str = "guests.refresh";
    pub const GUESTS_GET_KEY: &str = "guests.getKey";
    pub const GUESTS_DIAL: &str = "guests.dial";
    pub const GUESTS_HANG_UP: &str = "guests.hangUp";
    pub const VISITORS_ATTEST: &str = "visitors.attest";
    pub const VISITORS_LIST_OFFERS: &str = "visitors.listOffers";
    pub const AGENT_PROFILES_LIST: &str = "agentProfiles.list";
    pub const AGENT_PROFILES_SAVE: &str = "agentProfiles.save";
    pub const AGENT_PROFILES_DELETE: &str = "agentProfiles.delete";
    pub const AGENT_PROFILES_ADD_CONNECTOR: &str = "agentProfiles.addConnector";
    pub const AGENT_PROFILES_REMOVE_CONNECTOR: &str = "agentProfiles.removeConnector";
    pub const CONNECTORS_LIST: &str = "connectors.list";
    pub const CONNECTORS_CREATE: &str = "connectors.create";
    pub const CONNECTORS_DELETE: &str = "connectors.delete";
    pub const CONNECTORS_AUTHORIZE: &str = "connectors.authorize";
    pub const CONNECTORS_REVOKE: &str = "connectors.revoke";
    pub const GITHUB_APP_GET: &str = "githubApp.get";
    pub const GITHUB_APP_REGISTER: &str = "githubApp.register";
    pub const ALL: &[&str] = &[
        CREDENTIALS_ISSUE,
        CREDENTIALS_ISSUE_FOR_WINDOW,
        CREDENTIALS_LIST,
        CREDENTIALS_REVOKE,
        GROUPS_LIST,
        GROUPS_LIST_MEMBERS,
        GROUPS_CREATE,
        PEOPLE_RENAME,
        ORGANIZATION_GET_MEMBERSHIP_SOURCE,
        INVITES_CREATE,
        INVITES_LIST,
        INVITES_REVOKE,
        PEOPLE_REMOVE,
        PEOPLE_RESTORE,
        PEOPLE_SET_ROLE,
        GROUPS_RENAME,
        GROUPS_MOVE,
        GROUPS_DELETE,
        GROUPS_ADD_MEMBER,
        GROUPS_REMOVE_MEMBER,
        CREDENTIALS_CREATE_LOGIN_CODE,
        GRANTS_FOLLOW,
        GRANTS_SET,
        GRANTS_REVOKE,
        GRANTS_LIST,
        LINKED_FOLDERS_ADD,
        LINKED_FOLDERS_REMOVE,
        LINKED_FOLDERS_LIST,
        FOLDER_ASKS_ANSWER,
        FOLDER_GRANTS_SET,
        FOLDER_GRANTS_REVOKE,
        FOLDER_GRANTS_LIST,
        OWNERS_SET,
        OWNERS_LIST,
        OWNERS_LIST_PEOPLE,
        SHARES_SET,
        SHARES_REVOKE,
        SHARES_LIST,
        SHARES_LIST_RECEIVED,
        SHARES_LIST_SESSIONS,
        SHARES_GET_CANDIDATES,
        ORGANIZATION_LIST_KEYS,
        ORGANIZATION_ATTEST_GATEWAY,
        ORGANIZATION_ATTEST_GUEST,
        SHARE_OFFERS_CREATE,
        SHARE_OFFERS_REVOKE,
        SHARE_OFFERS_LIST,
        ORGANIZATION_LINK,
        ORGANIZATION_PROVE_GATEWAY,
        ORGANIZATION_UNLINK,
        ENTERPRISE_GET,
        ENTERPRISE_LEAVE,
        ENTERPRISE_GET_INVITE,
        ENTERPRISE_GET_WAITING_INVITE,
        ENTERPRISE_JOIN,
        ENTERPRISE_RENEW_LINK,
        ENTERPRISE_LIST_INVITES,
        ENTERPRISE_LIST_ADMINS,
        ENTERPRISE_PREPARE_CHANGE,
        ENTERPRISE_CREATE_INVITE,
        ENTERPRISE_REVOKE_INVITE,
        ENTERPRISE_REMOVE_ORGANIZATION,
        ENTERPRISE_SET_POLICY,
        ENTERPRISE_SET_IDENTITY,
        ENTERPRISE_SET_ADMINS,
        ENTERPRISE_RENAME_PERSON,
        ENTERPRISE_SUSPEND_PERSON,
        ENTERPRISE_REMOVE_PERSON,
        ENTERPRISE_RESTORE_PERSON,
        ENTERPRISE_LIST_PEOPLE,
        ORGANIZATION_GET_POLICY,
        ORGANIZATION_SET_POLICY,
        ENTERPRISE_SEARCH_PEOPLE,
        ENTERPRISE_LIST_TEAMS,
        ORGANIZATION_GET_LINK,
        GUESTS_REFRESH,
        GUESTS_GET_KEY,
        GUESTS_DIAL,
        GUESTS_HANG_UP,
        VISITORS_ATTEST,
        VISITORS_LIST_OFFERS,
        AGENT_PROFILES_LIST,
        AGENT_PROFILES_SAVE,
        AGENT_PROFILES_DELETE,
        AGENT_PROFILES_ADD_CONNECTOR,
        AGENT_PROFILES_REMOVE_CONNECTOR,
        CONNECTORS_LIST,
        CONNECTORS_CREATE,
        CONNECTORS_DELETE,
        CONNECTORS_AUTHORIZE,
        CONNECTORS_REVOKE,
        GITHUB_APP_GET,
        GITHUB_APP_REGISTER,
    ];
}
#[derive(Serialize)]
#[serde(untagged)]
pub enum CredentialsIssueAnswer {
    IssuedCredentialResult(shapes::IssuedCredentialResult),
    CredentialsIssueResult(shapes::CredentialsIssueResult),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsIssueError {
    CredentialCapacity,
    CredentialConflict,
    CredentialStoreUnavailable,
    DisplayNameRequired,
}
impl ErrorCode for CredentialsIssueError {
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
pub enum CredentialsIssueForWindowError {
    CredentialCapacity,
    CredentialConflict,
    CredentialNotFound,
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialsIssueForWindowError {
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
pub enum CredentialsListError {
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsRevokeError {
    AuditUnavailable,
    CredentialCapacity,
    CredentialConflict,
    CredentialNotFound,
    CredentialStoreUnavailable,
}
impl ErrorCode for CredentialsRevokeError {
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
pub enum GroupsListError {}
impl ErrorCode for GroupsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsListMembersError {
    GroupNotFound,
}
impl ErrorCode for GroupsListMembersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsCreateError {
    GroupParentNotFound,
    GroupTooDeep,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeopleRenameError {
    PersonNotFound,
    PersonLimitReached,
}
impl ErrorCode for PeopleRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationGetMembershipSourceError {}
impl ErrorCode for OrganizationGetMembershipSourceError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitesCreateError {
    PersonLimitReached,
    MembershipManagedByProvider,
    PersonStandingConflict,
}
impl ErrorCode for InvitesCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonLimitReached => "person_limit_reached",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitesListError {
    MembershipManagedByProvider,
}
impl ErrorCode for InvitesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitesRevokeError {
    PersonLimitReached,
    MembershipManagedByProvider,
    InviteNotFound,
    PersonStandingConflict,
}
impl ErrorCode for InvitesRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonLimitReached => "person_limit_reached",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::InviteNotFound => "invite_not_found",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeopleRemoveError {
    PersonNotFound,
    PersonLimitReached,
    MembershipManagedByProvider,
    PersonStandingConflict,
    PersonLastAdmin,
}
impl ErrorCode for PeopleRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeopleRestoreError {
    PersonNotFound,
    PersonLimitReached,
    MembershipManagedByProvider,
    PersonStandingConflict,
}
impl ErrorCode for PeopleRestoreError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeopleSetRoleError {
    PersonNotFound,
    PersonLimitReached,
    MembershipManagedByProvider,
    PersonStandingConflict,
    PersonLastAdmin,
}
impl ErrorCode for PeopleSetRoleError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsRenameError {
    GroupNotFound,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsMoveError {
    GroupNotFound,
    GroupParentNotFound,
    GroupRootFixed,
    GroupCycle,
    GroupTooDeep,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupCycle => "group_cycle",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsDeleteError {
    GroupNotFound,
    GroupRootFixed,
    GroupHasChildren,
    GroupOwnsResources,
    GroupHasShares,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupHasChildren => "group_has_children",
            Self::GroupOwnsResources => "group_owns_resources",
            Self::GroupHasShares => "group_has_shares",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsAddMemberError {
    GroupNotFound,
    GroupRootFixed,
    GroupMemberExists,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsAddMemberError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupMemberExists => "group_member_exists",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupsRemoveMemberError {
    GroupNotFound,
    GroupRootFixed,
    GroupNotMember,
    GroupMemberNotFound,
    GroupLimitReached,
}
impl ErrorCode for GroupsRemoveMemberError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupNotMember => "group_not_member",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupLimitReached => "group_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsCreateLoginCodeError {
    BrowserLoginCodesFull,
}
impl ErrorCode for CredentialsCreateLoginCodeError {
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
pub enum GrantsSetError {
    CapabilitiesRefused(shapes::SessionCapabilitiesRefusedDetails),
    SessionDeleted,
    SessionNotFound,
    DeviceNotPaired,
}
impl ErrorCode for GrantsSetError {
    fn code(&self) -> &'static str {
        match self {
            Self::CapabilitiesRefused(_) => "capabilities_refused",
            Self::SessionDeleted => "session_deleted",
            Self::SessionNotFound => "session_not_found",
            Self::DeviceNotPaired => "device_not_paired",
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
pub enum GrantsRevokeError {
    SessionDeleted,
    SessionNotFound,
}
impl ErrorCode for GrantsRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionDeleted => "session_deleted",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantsListError {
    SessionDeleted,
    SessionNotFound,
}
impl ErrorCode for GrantsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionDeleted => "session_deleted",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedFoldersAddError {
    TooManyFolders,
    NotAFolder,
    PathNotFound,
    FolderNotSupported,
}
impl ErrorCode for LinkedFoldersAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TooManyFolders => "too_many_folders",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::FolderNotSupported => "folder_not_supported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedFoldersRemoveError {}
impl ErrorCode for LinkedFoldersRemoveError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedFoldersListError {}
impl ErrorCode for LinkedFoldersListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderAsksAnswerError {
    TooManyFolders,
    FolderAskGone,
    NotAFolder,
    PathNotFound,
    FolderNotSupported,
}
impl ErrorCode for FolderAsksAnswerError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TooManyFolders => "too_many_folders",
            Self::FolderAskGone => "folder_ask_gone",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::FolderNotSupported => "folder_not_supported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderGrantsSetError {
    NotAFolder,
    PathNotFound,
    DeviceNotPaired,
    FolderNotSupported,
}
impl ErrorCode for FolderGrantsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::DeviceNotPaired => "device_not_paired",
            Self::FolderNotSupported => "folder_not_supported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderGrantsRevokeError {
    DeviceNotPaired,
}
impl ErrorCode for FolderGrantsRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DeviceNotPaired => "device_not_paired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderGrantsListError {}
impl ErrorCode for FolderGrantsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnersSetError {
    ProjectHoldsIssues,
    OwnerRequired,
    ProfileNotUsable,
}
impl ErrorCode for OwnersSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectHoldsIssues => "project_holds_issues",
            Self::OwnerRequired => "owner_required",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
}
impl ReadBack for OwnersSetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_holds_issues" => Some(Self::ProjectHoldsIssues),
            "owner_required" => Some(Self::OwnerRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnersListError {}
impl ErrorCode for OwnersListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for OwnersListError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnersListPeopleError {}
impl ErrorCode for OwnersListPeopleError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for OwnersListPeopleError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesSetError {
    ShareNotFound,
    ShareSubjectNotFound,
    ShareLimitReached,
}
impl ErrorCode for SharesSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
            Self::ShareSubjectNotFound => "share_subject_not_found",
            Self::ShareLimitReached => "share_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesRevokeError {
    ShareNotFound,
}
impl ErrorCode for SharesRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesListError {
    ShareNotFound,
}
impl ErrorCode for SharesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ShareNotFound => "share_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesListReceivedError {}
impl ErrorCode for SharesListReceivedError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesListSessionsError {}
impl ErrorCode for SharesListSessionsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharesGetCandidatesError {}
impl ErrorCode for SharesGetCandidatesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationListKeysError {}
impl ErrorCode for OrganizationListKeysError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationAttestGatewayError {
    GatewayProofInvalid,
    NotAMember,
    OfferLimitReached,
}
impl ErrorCode for OrganizationAttestGatewayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GatewayProofInvalid => "gateway_proof_invalid",
            Self::NotAMember => "not_a_member",
            Self::OfferLimitReached => "offer_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationAttestGuestError {
    NoOffer,
    NotAMember,
    OfferLimitReached,
}
impl ErrorCode for OrganizationAttestGuestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NoOffer => "no_offer",
            Self::NotAMember => "not_a_member",
            Self::OfferLimitReached => "offer_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOffersCreateError {
    NotAMember,
    NotRegistered,
    OfferLimitReached,
    SubjectNotFound,
}
impl ErrorCode for ShareOffersCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
            Self::NotRegistered => "not_registered",
            Self::OfferLimitReached => "offer_limit_reached",
            Self::SubjectNotFound => "subject_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOffersRevokeError {
    NotAMember,
    OfferLimitReached,
    OfferNotFound,
}
impl ErrorCode for ShareOffersRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
            Self::OfferLimitReached => "offer_limit_reached",
            Self::OfferNotFound => "offer_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareOffersListError {
    NotAMember,
}
impl ErrorCode for ShareOffersListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAMember => "not_a_member",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationLinkError {
    OrganizationMismatch,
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
impl ErrorCode for OrganizationLinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrganizationMismatch => "organization_mismatch",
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
pub enum OrganizationProveGatewayError {
    OrganizationMismatch,
    PersonMismatch,
}
impl ErrorCode for OrganizationProveGatewayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrganizationMismatch => "organization_mismatch",
            Self::PersonMismatch => "person_mismatch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationUnlinkError {}
impl ErrorCode for OrganizationUnlinkError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseGetError {}
impl ErrorCode for EnterpriseGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseLeaveError {
    EnterpriseOfOne,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterprisePublicationTooLarge,
}
impl ErrorCode for EnterpriseLeaveError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseGetInviteError {
    InviteTokenInvalid,
}
impl ErrorCode for EnterpriseGetInviteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::InviteTokenInvalid => "invite_token_invalid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseGetWaitingInviteError {}
impl ErrorCode for EnterpriseGetWaitingInviteError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseJoinError {
    InviteTokenInvalid,
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
}
impl ErrorCode for EnterpriseJoinError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRenewLinkError {
    InviteTokenInvalid,
}
impl ErrorCode for EnterpriseRenewLinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::InviteTokenInvalid => "invite_token_invalid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseListInvitesError {}
impl ErrorCode for EnterpriseListInvitesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseListAdminsError {}
impl ErrorCode for EnterpriseListAdminsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterprisePrepareChangeError {}
impl ErrorCode for EnterprisePrepareChangeError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterpriseCreateInviteError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseCreateInviteError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRevokeInviteError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRevokeInviteError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRemoveOrganizationError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRemoveOrganizationError {
    fn code(&self) -> &'static str {
        match self {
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
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSetPolicyError {
    fn code(&self) -> &'static str {
        match self {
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
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSetIdentityError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseSetAdminsError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSetAdminsError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRenamePersonError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRenamePersonError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseSuspendPersonError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseSuspendPersonError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRemovePersonError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRemovePersonError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseRestorePersonError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
    EnterpriseSignInRequired,
}
impl ErrorCode for EnterpriseRestorePersonError {
    fn code(&self) -> &'static str {
        match self {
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
pub enum EnterpriseListPeopleError {
    EnterpriseRefused(shapes::EnterpriseRefusedDetails),
}
impl ErrorCode for EnterpriseListPeopleError {
    fn code(&self) -> &'static str {
        match self {
            Self::EnterpriseRefused(_) => "enterprise_refused",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::EnterpriseRefused(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationGetPolicyError {}
impl ErrorCode for OrganizationGetPolicyError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationSetPolicyError {
    OrganizationPolicyLimitReached,
}
impl ErrorCode for OrganizationSetPolicyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrganizationPolicyLimitReached => "organization_policy_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseSearchPeopleError {
    DirectoryViewTooOld,
    PageExpired,
}
impl ErrorCode for EnterpriseSearchPeopleError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DirectoryViewTooOld => "directory_view_too_old",
            Self::PageExpired => "page_expired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterpriseListTeamsError {
    DirectoryViewTooOld,
}
impl ErrorCode for EnterpriseListTeamsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DirectoryViewTooOld => "directory_view_too_old",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationGetLinkError {}
impl ErrorCode for OrganizationGetLinkError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestsRefreshError {
    GuestEnded,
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
impl ErrorCode for GuestsRefreshError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestEnded => "guest_ended",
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
pub enum GuestsGetKeyError {
    OrganizationNotLinked,
}
impl ErrorCode for GuestsGetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrganizationNotLinked => "organization_not_linked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestsDialError {
    GuestLimitReached,
    OrganizationNotLinked,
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
impl ErrorCode for GuestsDialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GuestLimitReached => "guest_limit_reached",
            Self::OrganizationNotLinked => "organization_not_linked",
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
pub enum GuestsHangUpError {
    OrganizationNotLinked,
}
impl ErrorCode for GuestsHangUpError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OrganizationNotLinked => "organization_not_linked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitorsAttestError {
    NotActiveMember,
    NotAPerson,
    SharingInOff,
    TargetHasNoOrigin,
    TargetNotJoined,
    ViewTooOld,
}
impl ErrorCode for VisitorsAttestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotActiveMember => "not_active_member",
            Self::NotAPerson => "not_a_person",
            Self::SharingInOff => "sharing_in_off",
            Self::TargetHasNoOrigin => "target_has_no_origin",
            Self::TargetNotJoined => "target_not_joined",
            Self::ViewTooOld => "view_too_old",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitorsListOffersError {
    NotAPerson,
    SharingInOff,
    ViewTooOld,
}
impl ErrorCode for VisitorsListOffersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAPerson => "not_a_person",
            Self::SharingInOff => "sharing_in_off",
            Self::ViewTooOld => "view_too_old",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentProfilesListError {}
impl ErrorCode for AgentProfilesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentProfilesSaveError {
    ProfileNotFound,
    ProfileOwnerNotFound,
    ProfileAgentUnsupported,
    ProfileModelUnknown,
    ProfileLimitReached,
}
impl ErrorCode for AgentProfilesSaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileOwnerNotFound => "profile_owner_not_found",
            Self::ProfileAgentUnsupported => "profile_agent_unsupported",
            Self::ProfileModelUnknown => "profile_model_unknown",
            Self::ProfileLimitReached => "profile_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentProfilesDeleteError {
    ProfileNotFound,
    ProfileInUse,
}
impl ErrorCode for AgentProfilesDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileInUse => "profile_in_use",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentProfilesAddConnectorError {
    ProfileNotFound,
    ConnectorNotFound,
    ConnectorNotAttachable,
    ProfileLimitReached,
}
impl ErrorCode for AgentProfilesAddConnectorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorNotAttachable => "connector_not_attachable",
            Self::ProfileLimitReached => "profile_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentProfilesRemoveConnectorError {
    ProfileNotFound,
}
impl ErrorCode for AgentProfilesRemoveConnectorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProfileNotFound => "profile_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorsListError {}
impl ErrorCode for ConnectorsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorsCreateError {
    ConnectorNotFound,
    ConnectorOwnerNotFound,
    ConnectorUrlInvalid,
    ConnectorLimitReached,
    GithubAppNotRegistered,
    GithubAppUnavailable,
    GithubInstallationUnknown,
}
impl ErrorCode for ConnectorsCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorOwnerNotFound => "connector_owner_not_found",
            Self::ConnectorUrlInvalid => "connector_url_invalid",
            Self::ConnectorLimitReached => "connector_limit_reached",
            Self::GithubAppNotRegistered => "github_app_not_registered",
            Self::GithubAppUnavailable => "github_app_unavailable",
            Self::GithubInstallationUnknown => "github_installation_unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorsDeleteError {
    ConnectorNotFound,
    ConnectorInUse,
}
impl ErrorCode for ConnectorsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorInUse => "connector_in_use",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorsAuthorizeError {
    ConnectorNotFound,
    ConnectorRegistrationUnsupported,
    ConnectorDiscoveryFailed,
    ConnectorLimitReached,
}
impl ErrorCode for ConnectorsAuthorizeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorRegistrationUnsupported => "connector_registration_unsupported",
            Self::ConnectorDiscoveryFailed => "connector_discovery_failed",
            Self::ConnectorLimitReached => "connector_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorsRevokeError {
    ConnectorNotFound,
}
impl ErrorCode for ConnectorsRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConnectorNotFound => "connector_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAppGetError {
    GithubAppUnavailable,
}
impl ErrorCode for GithubAppGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubAppUnavailable => "github_app_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAppRegisterError {
    GithubAppUnavailable,
}
impl ErrorCode for GithubAppRegisterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubAppUnavailable => "github_app_unavailable",
        }
    }
}
pub struct CredentialsIssue;
impl Method for CredentialsIssue {
    const NAME: &'static str = names::CREDENTIALS_ISSUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::CredentialsIssueParams;
    type Answer = CredentialsIssueAnswer;
    type Error = CredentialsIssueError;
}
pub struct CredentialsIssueForWindow;
impl Method for CredentialsIssueForWindow {
    const NAME: &'static str = names::CREDENTIALS_ISSUE_FOR_WINDOW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialsIssueForWindowParams;
    type Answer = shapes::IssuedCredentialResult;
    type Error = CredentialsIssueForWindowError;
}
pub struct CredentialsList;
impl Method for CredentialsList {
    const NAME: &'static str = names::CREDENTIALS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialsListParams;
    type Answer = shapes::CredentialsListResult;
    type Error = CredentialsListError;
}
pub struct CredentialsRevoke;
impl Method for CredentialsRevoke {
    const NAME: &'static str = names::CREDENTIALS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CredentialsRevokeParams;
    type Answer = shapes::CredentialsRevokeResult;
    type Error = CredentialsRevokeError;
}
pub struct GroupsList;
impl Method for GroupsList {
    const NAME: &'static str = names::GROUPS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GroupsListResult;
    type Error = GroupsListError;
}
pub struct GroupsListMembers;
impl Method for GroupsListMembers {
    const NAME: &'static str = names::GROUPS_LIST_MEMBERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupsListMembersParams;
    type Answer = shapes::GroupsListMembersResult;
    type Error = GroupsListMembersError;
}
pub struct GroupsCreate;
impl Method for GroupsCreate {
    const NAME: &'static str = names::GROUPS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupsCreateParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsCreateError;
}
pub struct PeopleRename;
impl Method for PeopleRename {
    const NAME: &'static str = names::PEOPLE_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeopleRenameParams;
    type Answer = shapes::PeopleRenameResult;
    type Error = PeopleRenameError;
}
pub struct OrganizationGetMembershipSource;
impl Method for OrganizationGetMembershipSource {
    const NAME: &'static str = names::ORGANIZATION_GET_MEMBERSHIP_SOURCE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrganizationGetMembershipSourceResult;
    type Error = OrganizationGetMembershipSourceError;
}
pub struct InvitesCreate;
impl Method for InvitesCreate {
    const NAME: &'static str = names::INVITES_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::InvitesCreateParams;
    type Answer = shapes::InvitesCreateResult;
    type Error = InvitesCreateError;
}
pub struct InvitesList;
impl Method for InvitesList {
    const NAME: &'static str = names::INVITES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::InvitesListParams;
    type Answer = shapes::InvitesListResult;
    type Error = InvitesListError;
}
pub struct InvitesRevoke;
impl Method for InvitesRevoke {
    const NAME: &'static str = names::INVITES_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::InvitesRevokeParams;
    type Answer = shapes::PersonChangeResult;
    type Error = InvitesRevokeError;
}
pub struct PeopleRemove;
impl Method for PeopleRemove {
    const NAME: &'static str = names::PEOPLE_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeopleRemoveParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PeopleRemoveError;
}
pub struct PeopleRestore;
impl Method for PeopleRestore {
    const NAME: &'static str = names::PEOPLE_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeopleRestoreParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PeopleRestoreError;
}
pub struct PeopleSetRole;
impl Method for PeopleSetRole {
    const NAME: &'static str = names::PEOPLE_SET_ROLE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeopleSetRoleParams;
    type Answer = shapes::PersonChangeResult;
    type Error = PeopleSetRoleError;
}
pub struct GroupsRename;
impl Method for GroupsRename {
    const NAME: &'static str = names::GROUPS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupsRenameParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsRenameError;
}
pub struct GroupsMove;
impl Method for GroupsMove {
    const NAME: &'static str = names::GROUPS_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupsMoveParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsMoveError;
}
pub struct GroupsDelete;
impl Method for GroupsDelete {
    const NAME: &'static str = names::GROUPS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupsDeleteParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsDeleteError;
}
pub struct GroupsAddMember;
impl Method for GroupsAddMember {
    const NAME: &'static str = names::GROUPS_ADD_MEMBER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMemberParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsAddMemberError;
}
pub struct GroupsRemoveMember;
impl Method for GroupsRemoveMember {
    const NAME: &'static str = names::GROUPS_REMOVE_MEMBER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GroupMemberParams;
    type Answer = shapes::GroupChangeResult;
    type Error = GroupsRemoveMemberError;
}
pub struct CredentialsCreateLoginCode;
impl Method for CredentialsCreateLoginCode {
    const NAME: &'static str = names::CREDENTIALS_CREATE_LOGIN_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CredentialsCreateLoginCodeResult;
    type Error = CredentialsCreateLoginCodeError;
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
pub struct GrantsSet;
impl Method for GrantsSet {
    const NAME: &'static str = names::GRANTS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GrantsSetParams;
    type Answer = shapes::GrantsSetResult;
    type Error = GrantsSetError;
}
pub struct GrantsRevoke;
impl Method for GrantsRevoke {
    const NAME: &'static str = names::GRANTS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GrantsRevokeParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = GrantsRevokeError;
}
pub struct GrantsList;
impl Method for GrantsList {
    const NAME: &'static str = names::GRANTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GrantsListParams;
    type Answer = shapes::GrantsListResult;
    type Error = GrantsListError;
}
pub struct LinkedFoldersAdd;
impl Method for LinkedFoldersAdd {
    const NAME: &'static str = names::LINKED_FOLDERS_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::LinkedFoldersAddParams;
    type Answer = shapes::LinkedFolder;
    type Error = LinkedFoldersAddError;
}
pub struct LinkedFoldersRemove;
impl Method for LinkedFoldersRemove {
    const NAME: &'static str = names::LINKED_FOLDERS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::LinkedFoldersRemoveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = LinkedFoldersRemoveError;
}
pub struct LinkedFoldersList;
impl Method for LinkedFoldersList {
    const NAME: &'static str = names::LINKED_FOLDERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::LinkedFoldersListParams;
    type Answer = shapes::LinkedFolderList;
    type Error = LinkedFoldersListError;
}
pub struct FolderAsksAnswer;
impl Method for FolderAsksAnswer {
    const NAME: &'static str = names::FOLDER_ASKS_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderAsksAnswerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = FolderAsksAnswerError;
}
pub struct FolderGrantsSet;
impl Method for FolderGrantsSet {
    const NAME: &'static str = names::FOLDER_GRANTS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderGrantsSetParams;
    type Answer = shapes::FolderGrantsSetResult;
    type Error = FolderGrantsSetError;
}
pub struct FolderGrantsRevoke;
impl Method for FolderGrantsRevoke {
    const NAME: &'static str = names::FOLDER_GRANTS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderGrantsRevokeParams;
    type Answer = shapes::FolderGrantsRevokeResult;
    type Error = FolderGrantsRevokeError;
}
pub struct FolderGrantsList;
impl Method for FolderGrantsList {
    const NAME: &'static str = names::FOLDER_GRANTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderGrantsListParams;
    type Answer = shapes::FolderGrantsListResult;
    type Error = FolderGrantsListError;
}
pub struct OwnersSet;
impl Method for OwnersSet {
    const NAME: &'static str = names::OWNERS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OwnersSetParams;
    type Answer = shapes::OwnersSetResult;
    type Error = OwnersSetError;
}
pub struct OwnersList;
impl Method for OwnersList {
    const NAME: &'static str = names::OWNERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OwnersListResult;
    type Error = OwnersListError;
}
pub struct OwnersListPeople;
impl Method for OwnersListPeople {
    const NAME: &'static str = names::OWNERS_LIST_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OwnersListPeopleParams;
    type Answer = shapes::OwnersListPeopleResult;
    type Error = OwnersListPeopleError;
}
pub struct SharesSet;
impl Method for SharesSet {
    const NAME: &'static str = names::SHARES_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesSetParams;
    type Answer = shapes::ShareChangeResult;
    type Error = SharesSetError;
}
pub struct SharesRevoke;
impl Method for SharesRevoke {
    const NAME: &'static str = names::SHARES_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesRevokeParams;
    type Answer = shapes::ShareChangeResult;
    type Error = SharesRevokeError;
}
pub struct SharesList;
impl Method for SharesList {
    const NAME: &'static str = names::SHARES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesListParams;
    type Answer = shapes::SharesListResult;
    type Error = SharesListError;
}
pub struct SharesListReceived;
impl Method for SharesListReceived {
    const NAME: &'static str = names::SHARES_LIST_RECEIVED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesListReceivedParams;
    type Answer = shapes::SharesListReceivedResult;
    type Error = SharesListReceivedError;
}
pub struct SharesListSessions;
impl Method for SharesListSessions {
    const NAME: &'static str = names::SHARES_LIST_SESSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesListSessionsParams;
    type Answer = shapes::SharesListSessionsResult;
    type Error = SharesListSessionsError;
}
pub struct SharesGetCandidates;
impl Method for SharesGetCandidates {
    const NAME: &'static str = names::SHARES_GET_CANDIDATES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SharesGetCandidatesParams;
    type Answer = shapes::SharesGetCandidatesResult;
    type Error = SharesGetCandidatesError;
}
pub struct OrganizationListKeys;
impl Method for OrganizationListKeys {
    const NAME: &'static str = names::ORGANIZATION_LIST_KEYS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrganizationListKeysResult;
    type Error = OrganizationListKeysError;
}
pub struct OrganizationAttestGateway;
impl Method for OrganizationAttestGateway {
    const NAME: &'static str = names::ORGANIZATION_ATTEST_GATEWAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrganizationAttestGatewayParams;
    type Answer = shapes::OrganizationStatementResult;
    type Error = OrganizationAttestGatewayError;
}
pub struct OrganizationAttestGuest;
impl Method for OrganizationAttestGuest {
    const NAME: &'static str = names::ORGANIZATION_ATTEST_GUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrganizationAttestGuestParams;
    type Answer = shapes::OrganizationStatementResult;
    type Error = OrganizationAttestGuestError;
}
pub struct ShareOffersCreate;
impl Method for ShareOffersCreate {
    const NAME: &'static str = names::SHARE_OFFERS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOffersCreateParams;
    type Answer = shapes::ShareOffersCreateResult;
    type Error = ShareOffersCreateError;
}
pub struct ShareOffersRevoke;
impl Method for ShareOffersRevoke {
    const NAME: &'static str = names::SHARE_OFFERS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOffersRevokeParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ShareOffersRevokeError;
}
pub struct ShareOffersList;
impl Method for ShareOffersList {
    const NAME: &'static str = names::SHARE_OFFERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ShareOffersListParams;
    type Answer = shapes::ShareOffersListResult;
    type Error = ShareOffersListError;
}
pub struct OrganizationLink;
impl Method for OrganizationLink {
    const NAME: &'static str = names::ORGANIZATION_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrganizationLinkParams;
    type Answer = shapes::OrganizationLinkStatusResult;
    type Error = OrganizationLinkError;
}
pub struct OrganizationProveGateway;
impl Method for OrganizationProveGateway {
    const NAME: &'static str = names::ORGANIZATION_PROVE_GATEWAY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrganizationProveGatewayParams;
    type Answer = shapes::OrganizationProveGatewayResult;
    type Error = OrganizationProveGatewayError;
}
pub struct OrganizationUnlink;
impl Method for OrganizationUnlink {
    const NAME: &'static str = names::ORGANIZATION_UNLINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrganizationUnlinkResult;
    type Error = OrganizationUnlinkError;
}
pub struct EnterpriseGet;
impl Method for EnterpriseGet {
    const NAME: &'static str = names::ENTERPRISE_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseGetResult;
    type Error = EnterpriseGetError;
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
pub struct EnterpriseGetInvite;
impl Method for EnterpriseGetInvite {
    const NAME: &'static str = names::ENTERPRISE_GET_INVITE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseTokenParams;
    type Answer = shapes::EnterpriseGetInviteResult;
    type Error = EnterpriseGetInviteError;
}
pub struct EnterpriseGetWaitingInvite;
impl Method for EnterpriseGetWaitingInvite {
    const NAME: &'static str = names::ENTERPRISE_GET_WAITING_INVITE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseGetWaitingInviteResult;
    type Error = EnterpriseGetWaitingInviteError;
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
pub struct EnterpriseRenewLink;
impl Method for EnterpriseRenewLink {
    const NAME: &'static str = names::ENTERPRISE_RENEW_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::EnterpriseTokenParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRenewLinkError;
}
pub struct EnterpriseListInvites;
impl Method for EnterpriseListInvites {
    const NAME: &'static str = names::ENTERPRISE_LIST_INVITES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseListInvitesResult;
    type Error = EnterpriseListInvitesError;
}
pub struct EnterpriseListAdmins;
impl Method for EnterpriseListAdmins {
    const NAME: &'static str = names::ENTERPRISE_LIST_ADMINS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::EnterpriseListAdminsResult;
    type Error = EnterpriseListAdminsError;
}
pub struct EnterprisePrepareChange;
impl Method for EnterprisePrepareChange {
    const NAME: &'static str = names::ENTERPRISE_PREPARE_CHANGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePrepareChangeParams;
    type Answer = shapes::EnterprisePrepareChangeResult;
    type Error = EnterprisePrepareChangeError;
}
pub struct EnterpriseCreateInvite;
impl Method for EnterpriseCreateInvite {
    const NAME: &'static str = names::ENTERPRISE_CREATE_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseCreateInviteParams;
    type Answer = shapes::EnterpriseCreateInviteResult;
    type Error = EnterpriseCreateInviteError;
}
pub struct EnterpriseRevokeInvite;
impl Method for EnterpriseRevokeInvite {
    const NAME: &'static str = names::ENTERPRISE_REVOKE_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseRevokeInviteParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRevokeInviteError;
}
pub struct EnterpriseRemoveOrganization;
impl Method for EnterpriseRemoveOrganization {
    const NAME: &'static str = names::ENTERPRISE_REMOVE_ORGANIZATION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseRemoveOrganizationParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRemoveOrganizationError;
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
pub struct EnterpriseSetAdmins;
impl Method for EnterpriseSetAdmins {
    const NAME: &'static str = names::ENTERPRISE_SET_ADMINS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseSetAdminsParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseSetAdminsError;
}
pub struct EnterpriseRenamePerson;
impl Method for EnterpriseRenamePerson {
    const NAME: &'static str = names::ENTERPRISE_RENAME_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseRenamePersonParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRenamePersonError;
}
pub struct EnterpriseSuspendPerson;
impl Method for EnterpriseSuspendPerson {
    const NAME: &'static str = names::ENTERPRISE_SUSPEND_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseSuspendPersonError;
}
pub struct EnterpriseRemovePerson;
impl Method for EnterpriseRemovePerson {
    const NAME: &'static str = names::ENTERPRISE_REMOVE_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRemovePersonError;
}
pub struct EnterpriseRestorePerson;
impl Method for EnterpriseRestorePerson {
    const NAME: &'static str = names::ENTERPRISE_RESTORE_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterprisePersonStandingParams;
    type Answer = shapes::EnterpriseRevisionResult;
    type Error = EnterpriseRestorePersonError;
}
pub struct EnterpriseListPeople;
impl Method for EnterpriseListPeople {
    const NAME: &'static str = names::ENTERPRISE_LIST_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseListPeopleParams;
    type Answer = shapes::EnterpriseListPeopleResult;
    type Error = EnterpriseListPeopleError;
}
pub struct OrganizationGetPolicy;
impl Method for OrganizationGetPolicy {
    const NAME: &'static str = names::ORGANIZATION_GET_POLICY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrganizationGetPolicyResult;
    type Error = OrganizationGetPolicyError;
}
pub struct OrganizationSetPolicy;
impl Method for OrganizationSetPolicy {
    const NAME: &'static str = names::ORGANIZATION_SET_POLICY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::OrganizationSetPolicyParams;
    type Answer = shapes::OrganizationSetPolicyResult;
    type Error = OrganizationSetPolicyError;
}
pub struct EnterpriseSearchPeople;
impl Method for EnterpriseSearchPeople {
    const NAME: &'static str = names::ENTERPRISE_SEARCH_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseSearchPeopleParams;
    type Answer = shapes::EnterpriseSearchPeopleResult;
    type Error = EnterpriseSearchPeopleError;
}
pub struct EnterpriseListTeams;
impl Method for EnterpriseListTeams {
    const NAME: &'static str = names::ENTERPRISE_LIST_TEAMS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::EnterpriseListTeamsParams;
    type Answer = shapes::EnterpriseListTeamsResult;
    type Error = EnterpriseListTeamsError;
}
pub struct OrganizationGetLink;
impl Method for OrganizationGetLink {
    const NAME: &'static str = names::ORGANIZATION_GET_LINK;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::OrganizationLinkStatusResult;
    type Error = OrganizationGetLinkError;
}
pub struct GuestsRefresh;
impl Method for GuestsRefresh {
    const NAME: &'static str = names::GUESTS_REFRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestsRefreshParams;
    type Answer = shapes::GuestsRefreshResult;
    type Error = GuestsRefreshError;
}
pub struct GuestsGetKey;
impl Method for GuestsGetKey {
    const NAME: &'static str = names::GUESTS_GET_KEY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GuestsGetKeyResult;
    type Error = GuestsGetKeyError;
}
pub struct GuestsDial;
impl Method for GuestsDial {
    const NAME: &'static str = names::GUESTS_DIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestsDialParams;
    type Answer = shapes::GuestsDialResult;
    type Error = GuestsDialError;
}
pub struct GuestsHangUp;
impl Method for GuestsHangUp {
    const NAME: &'static str = names::GUESTS_HANG_UP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GuestsHangUpParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = GuestsHangUpError;
}
pub struct VisitorsAttest;
impl Method for VisitorsAttest {
    const NAME: &'static str = names::VISITORS_ATTEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.visit");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VisitorsAttestParams;
    type Answer = shapes::VisitorsAttestResult;
    type Error = VisitorsAttestError;
}
pub struct VisitorsListOffers;
impl Method for VisitorsListOffers {
    const NAME: &'static str = names::VISITORS_LIST_OFFERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.visit");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VisitorsListOffersResult;
    type Error = VisitorsListOffersError;
}
pub struct AgentProfilesList;
impl Method for AgentProfilesList {
    const NAME: &'static str = names::AGENT_PROFILES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentProfilesListParams;
    type Answer = shapes::AgentProfilesListResult;
    type Error = AgentProfilesListError;
}
pub struct AgentProfilesSave;
impl Method for AgentProfilesSave {
    const NAME: &'static str = names::AGENT_PROFILES_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentProfilesSaveParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = AgentProfilesSaveError;
}
pub struct AgentProfilesDelete;
impl Method for AgentProfilesDelete {
    const NAME: &'static str = names::AGENT_PROFILES_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentProfilesDeleteParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = AgentProfilesDeleteError;
}
pub struct AgentProfilesAddConnector;
impl Method for AgentProfilesAddConnector {
    const NAME: &'static str = names::AGENT_PROFILES_ADD_CONNECTOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileConnectorParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = AgentProfilesAddConnectorError;
}
pub struct AgentProfilesRemoveConnector;
impl Method for AgentProfilesRemoveConnector {
    const NAME: &'static str = names::AGENT_PROFILES_REMOVE_CONNECTOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProfileConnectorParams;
    type Answer = shapes::ProfileChangeResult;
    type Error = AgentProfilesRemoveConnectorError;
}
pub struct ConnectorsList;
impl Method for ConnectorsList {
    const NAME: &'static str = names::CONNECTORS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConnectorsListParams;
    type Answer = shapes::ConnectorsListResult;
    type Error = ConnectorsListError;
}
pub struct ConnectorsCreate;
impl Method for ConnectorsCreate {
    const NAME: &'static str = names::CONNECTORS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorsCreateParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorsCreateError;
}
pub struct ConnectorsDelete;
impl Method for ConnectorsDelete {
    const NAME: &'static str = names::CONNECTORS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorsDeleteError;
}
pub struct ConnectorsAuthorize;
impl Method for ConnectorsAuthorize {
    const NAME: &'static str = names::CONNECTORS_AUTHORIZE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorsAuthorizeResult;
    type Error = ConnectorsAuthorizeError;
}
pub struct ConnectorsRevoke;
impl Method for ConnectorsRevoke {
    const NAME: &'static str = names::CONNECTORS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::ConnectorRefParams;
    type Answer = shapes::ConnectorChangeResult;
    type Error = ConnectorsRevokeError;
}
pub struct GithubAppGet;
impl Method for GithubAppGet {
    const NAME: &'static str = names::GITHUB_APP_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GithubAppGetParams;
    type Answer = shapes::GithubAppGetResult;
    type Error = GithubAppGetError;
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
