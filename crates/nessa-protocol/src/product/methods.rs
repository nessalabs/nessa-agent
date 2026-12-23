#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{
    ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit, WithDetails,
};
use serde::Serialize;
use serde_json::{json, Value};

use super::generated as dto;
use crate::product_contract::generated as outcomes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlistedCode(pub &'static str);
impl ErrorCode for UnlistedCode {
    fn code(&self) -> &'static str {
        self.0
    }
}
impl ErrorCode for dto::ShareErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ChangesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::AppsErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for outcomes::ConversationErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::AgentRuntimeCommandErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for outcomes::RecordReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for outcomes::CatalogueReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::PairingErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::PeerErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ChannelErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::VaultErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::Agent37ErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::CloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::AwsSetupErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::CloudBoxErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::IssueErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::GuestErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::BudgetErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ConnectorErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ModelAccountErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ProfileErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::NessaCloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::NessaCloudHooksErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::LibraryErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::DocErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::PageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::CopiesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::AccountKeyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::CloudUsageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::TabErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ErrorCode for dto::ComputeErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Serialize)]
#[serde(untagged)]
pub enum CredentialIssueAnswer {
    IssuedCredentialResult(dto::IssuedCredentialResult),
    ExistingCredentialResult(dto::ExistingCredentialResult),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationRemoveError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationRemoveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationCloseError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    AttachmentCleanupUnavailable,
}
impl ErrorCode for ConversationCloseError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::AttachmentCleanupUnavailable => "attachment_cleanup_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationCloseError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "attachment_cleanup_unavailable" => Some(Self::AttachmentCleanupUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationReorderError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionUnresolved,
}
impl ErrorCode for ConversationReorderError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationReorderError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordListError {
    AppNotInstalled,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordReadError {
    AppsStorageUnavailable,
}
impl ErrorCode for RecordReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordWriteError {
    AppNotInstalled,
    AppRecordConflict(dto::AppRecordConflict),
    AppRecordsFull,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordWriteError {
    fn code(&self) -> &'static str {
        match self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppRecordConflict(_) => "app_record_conflict",
            Self::AppRecordsFull => "app_records_full",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AppRecordConflict(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordDeleteError {
    AppNotInstalled,
    AppRecordConflict(dto::AppRecordConflict),
    AppsAuditUnavailable,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordDeleteError {
    fn code(&self) -> &'static str {
        match self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppRecordConflict(_) => "app_record_conflict",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AppRecordConflict(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsFollowError {
    FollowLimitReached,
}
impl ErrorCode for AgentsFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowsStopError {}
impl ErrorCode for FollowsStopError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSetApprovalModeError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
}
impl ErrorCode for ConversationSetApprovalModeError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationSetApprovalModeError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersListError {
    McpServersNotConfigured,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersListError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersSaveError {
    McpServersNotConfigured,
    McpServersInvalid(dto::McpServersInvalidDetails),
    McpServersReservedName,
    McpServersNotFound,
    McpServersRevisionConflict(dto::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
    AuditUnavailable(dto::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServersAuthorizationHeld(dto::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid(_) => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServersAuthorizationHeld(_) => "mcp_servers_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersInvalid(details) => Some(json!(details)),
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServersAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersRemoveError {
    McpServersNotConfigured,
    McpServersReservedName,
    McpServersNotFound,
    McpServersRevisionConflict(dto::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
    AuditUnavailable(dto::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServersAuthorizationHeld(dto::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServersAuthorizationHeld(_) => "mcp_servers_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServersAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersInspectError {
    McpServersNotConfigured,
    McpServersInvalid(dto::McpServersInvalidDetails),
    McpServersReservedName,
    McpServersNotFound,
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
    AuditUnavailable(dto::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServerStartFailed,
    McpServerTimedOut,
    McpServerGone,
    McpServerMalformed,
    McpServerRemoteError(Option<dto::McpRemoteErrorDetails>),
    McpServerUnreachable,
    McpServerUnauthorized,
    McpServerInsufficientScope,
    McpServerSessionCollision,
}
impl ErrorCode for McpServersInspectError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid(_) => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError(_) => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerSessionCollision => "mcp_server_session_collision",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersInvalid(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServerRemoteError(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersAuthorizeError {
    McpServersNotConfigured,
    McpServersNotFound,
    McpServersRevisionConflict(dto::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
    AuditUnavailable(dto::McpServersAuditUnavailableDetails),
    McpServersStoreUnavailable,
    McpServersRegistrationUnsupported,
    McpServersDiscoveryFailed,
    McpServersAuthorizationIncomplete,
}
impl ErrorCode for McpServersAuthorizeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStoreUnavailable => "mcp_servers_store_unavailable",
            Self::McpServersRegistrationUnsupported => "mcp_servers_registration_unsupported",
            Self::McpServersDiscoveryFailed => "mcp_servers_discovery_failed",
            Self::McpServersAuthorizationIncomplete => "mcp_servers_authorization_incomplete",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersRevokeError {
    McpServersNotConfigured,
    McpServersNotFound,
    McpServersRevisionConflict(dto::McpServersRevisionConflictDetails),
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<dto::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(dto::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersRevokeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubLiveEventsError {
    GithubNotConfigured,
    VaultLocked,
    GithubLiveUnavailable,
    GithubLiveCapacity,
}
impl ErrorCode for GithubLiveEventsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveCapacity => "github_live_capacity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubStatusError {
    GithubNotConfigured,
    VaultLocked,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubConnectError {
    GithubNotConfigured,
    VaultLocked,
    GithubUnreachable,
    GithubRejected,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCancelError {
    GithubNotConfigured,
    VaultLocked,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubCancelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubDisconnectError {
    GithubNotConfigured,
    VaultLocked,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubRepositoriesError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubRepositoriesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubFeedError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubFeedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCommentsError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubCommentsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAddCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubAddCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubReactCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubReactCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubUnreactCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubUnreactCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSetModelError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SelectionChanged,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for ConversationSetModelError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SelectionChanged => "selection_changed",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationSetModelError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "selection_changed" => Some(Self::SelectionChanged),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSwitchAgentError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for ConversationSwitchAgentError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationSwitchAgentError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationStartFreshError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<dto::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationStartFreshError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ConversationStartFreshError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationResetSandboxError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    AgentUnsupported,
    SandboxResetDenied,
    EnvironmentNotConfigured,
    TurnRunning,
    ConversationConfigurationChanged,
}
impl ErrorCode for ConversationResetSandboxError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::AgentUnsupported => "agent_unsupported",
            Self::SandboxResetDenied => "sandbox_reset_denied",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::TurnRunning => "turn_running",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
        }
    }
}
impl ReadBack for ConversationResetSandboxError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "sandbox_reset_denied" => Some(Self::SandboxResetDenied),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "turn_running" => Some(Self::TurnRunning),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStatusError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
}
impl ErrorCode for VoiceStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSaveKeyError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceSaveKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceForgetKeyError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceForgetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStartCallError {
    VoiceNotConfigured,
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    VaultLocked,
    VoiceKeyMissing,
    VoiceKeyRejected,
    VoiceUnreachable,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceStartCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::VaultLocked => "vault_locked",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}
impl ReadBack for VoiceStartCallError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "voice_not_configured" => Some(Self::VoiceNotConfigured),
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "vault_locked" => Some(Self::VaultLocked),
            "voice_key_missing" => Some(Self::VoiceKeyMissing),
            "voice_key_rejected" => Some(Self::VoiceKeyRejected),
            "voice_unreachable" => Some(Self::VoiceUnreachable),
            "voice_storage_unavailable" => Some(Self::VoiceStorageUnavailable),
            "voice_audit_unavailable" => Some(Self::VoiceAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceReadError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
    ConversationNotFound,
    ConversationDeleted,
    DecisionNotWaiting,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}
impl ReadBack for VoiceReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "voice_not_configured" => Some(Self::VoiceNotConfigured),
            "voice_grant_unknown" => Some(Self::VoiceGrantUnknown),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "decision_not_waiting" => Some(Self::DecisionNotWaiting),
            "voice_audit_unavailable" => Some(Self::VoiceAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRenewCallError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
}
impl ErrorCode for VoiceRenewCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceEndCallError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceEndCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueFollowError {
    FollowLimitReached,
    IssueNotPermitted,
}
impl ErrorCode for IssueFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::IssueNotPermitted => "issue_not_permitted",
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
    EnterpriseRefused(dto::EnterpriseRefusedDetails),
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
pub enum ArtifactFollowError {
    FollowLimitReached,
    ArtifactNotFound,
}
impl ErrorCode for ArtifactFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderListError {
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderCreateError {
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    LibraryLimitReached,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRenameError {
    FolderNotFound,
    StaleChange,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::StaleChange => "stale_change",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMoveError {
    FolderNotFound,
    ProjectNotFound,
    FolderCycle,
    DifferentOwner,
    LibraryLimitReached,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderDeleteError {
    FolderNotFound,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}
pub struct SessionAuthenticate;
impl Method for SessionAuthenticate {
    const NAME: &'static str = "session.authenticate";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::SessionAuthenticateParams;
    type Answer = dto::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct AuthSession;
impl Method for AuthSession {
    const NAME: &'static str = "auth.session";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct SessionRefresh;
impl Method for SessionRefresh {
    const NAME: &'static str = "session.refresh";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::SessionRefreshParams;
    type Answer = dto::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct ServerHealth;
impl Method for ServerHealth {
    const NAME: &'static str = "server.health";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = Value;
    type Error = UnlistedCode;
}
pub struct ServerReach;
impl Method for ServerReach {
    const NAME: &'static str = "server.reach";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::ServerReachResult;
    type Error = UnlistedCode;
}
pub struct ProvidersCloseIssue;
impl Method for ProvidersCloseIssue {
    const NAME: &'static str = "providers.closeIssue";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProviderCloseParams;
    type Answer = dto::ProviderCloseResult;
    type Error = UnlistedCode;
}
pub struct ProvidersProbe;
impl Method for ProvidersProbe {
    const NAME: &'static str = "providers.probe";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProviderProbeParams;
    type Answer = dto::ProviderProbeResult;
    type Error = UnlistedCode;
}
pub struct ServerActivity;
impl Method for ServerActivity {
    const NAME: &'static str = "server.activity";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::ServerActivityResult;
    type Error = UnlistedCode;
}
pub struct ServerDrain;
impl Method for ServerDrain {
    const NAME: &'static str = "server.drain";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::ServerDrainResult;
    type Error = UnlistedCode;
}
pub struct ServerReopen;
impl Method for ServerReopen {
    const NAME: &'static str = "server.reopen";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct CredentialIssue;
impl Method for CredentialIssue {
    const NAME: &'static str = "credential.issue";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::CredentialIssueParams;
    type Answer = CredentialIssueAnswer;
    type Error = CredentialIssueError;
}
pub struct CredentialIssueWindow;
impl Method for CredentialIssueWindow {
    const NAME: &'static str = "credential.issueWindow";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CredentialIssueWindowParams;
    type Answer = dto::IssuedCredentialResult;
    type Error = CredentialIssueWindowError;
}
pub struct CredentialList;
impl Method for CredentialList {
    const NAME: &'static str = "credential.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CredentialListParams;
    type Answer = dto::CredentialListResult;
    type Error = CredentialListError;
}
pub struct CredentialRevoke;
impl Method for CredentialRevoke {
    const NAME: &'static str = "credential.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CredentialRevokeParams;
    type Answer = dto::CredentialRevokeResult;
    type Error = CredentialRevokeError;
}
pub struct GroupList;
impl Method for GroupList {
    const NAME: &'static str = "group.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::GroupListResult;
    type Error = GroupListError;
}
pub struct GroupMembers;
impl Method for GroupMembers {
    const NAME: &'static str = "group.members";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupMembersParams;
    type Answer = dto::GroupMembersResult;
    type Error = GroupMembersError;
}
pub struct GroupCreate;
impl Method for GroupCreate {
    const NAME: &'static str = "group.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupCreateParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupCreateError;
}
pub struct PersonRename;
impl Method for PersonRename {
    const NAME: &'static str = "person.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonRenameParams;
    type Answer = dto::PersonRenameResult;
    type Error = PersonRenameError;
}
pub struct PersonMembership;
impl Method for PersonMembership {
    const NAME: &'static str = "person.membership";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::PersonMembershipResult;
    type Error = PersonMembershipError;
}
pub struct PersonInvite;
impl Method for PersonInvite {
    const NAME: &'static str = "person.invite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonInviteParams;
    type Answer = dto::PersonInviteResult;
    type Error = PersonInviteError;
}
pub struct PersonInvites;
impl Method for PersonInvites {
    const NAME: &'static str = "person.invites";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonInvitesParams;
    type Answer = dto::PersonInvitesResult;
    type Error = PersonInvitesError;
}
pub struct PersonWithdrawInvite;
impl Method for PersonWithdrawInvite {
    const NAME: &'static str = "person.withdrawInvite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonWithdrawInviteParams;
    type Answer = dto::PersonChangeResult;
    type Error = PersonWithdrawInviteError;
}
pub struct PersonRemove;
impl Method for PersonRemove {
    const NAME: &'static str = "person.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonRemoveParams;
    type Answer = dto::PersonChangeResult;
    type Error = PersonRemoveError;
}
pub struct PersonRestore;
impl Method for PersonRestore {
    const NAME: &'static str = "person.restore";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonRestoreParams;
    type Answer = dto::PersonChangeResult;
    type Error = PersonRestoreError;
}
pub struct PersonSetRole;
impl Method for PersonSetRole {
    const NAME: &'static str = "person.setRole";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("person.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PersonSetRoleParams;
    type Answer = dto::PersonChangeResult;
    type Error = PersonSetRoleError;
}
pub struct GroupRename;
impl Method for GroupRename {
    const NAME: &'static str = "group.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupRenameParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupRenameError;
}
pub struct GroupMove;
impl Method for GroupMove {
    const NAME: &'static str = "group.move";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupMoveParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupMoveError;
}
pub struct GroupDelete;
impl Method for GroupDelete {
    const NAME: &'static str = "group.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupDeleteParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupDeleteError;
}
pub struct GroupAddMember;
impl Method for GroupAddMember {
    const NAME: &'static str = "group.addMember";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupMemberParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupAddMemberError;
}
pub struct GroupRemoveMember;
impl Method for GroupRemoveMember {
    const NAME: &'static str = "group.removeMember";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("group.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GroupMemberParams;
    type Answer = dto::GroupChangeResult;
    type Error = GroupRemoveMemberError;
}
pub struct BrowserLoginCode;
impl Method for BrowserLoginCode {
    const NAME: &'static str = "browser.loginCode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BrowserLoginCodeResult;
    type Error = BrowserLoginCodeError;
}
pub struct ConversationCreate;
impl Method for ConversationCreate {
    const NAME: &'static str = "conversation.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["channelId", "environment"], Duration::from_millis(363000));
    type Params = dto::ConversationCreateParams;
    type Answer = dto::ConversationCreateResult;
    type Error = UnlistedCode;
}
pub struct ConversationRead;
impl Method for ConversationRead {
    const NAME: &'static str = "conversation.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationReadParams;
    type Answer = dto::ConversationView;
    type Error = UnlistedCode;
}
pub struct ConversationRecordsHead;
impl Method for ConversationRecordsHead {
    const NAME: &'static str = "conversation.recordsHead";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationRecordsHeadParams;
    type Answer = dto::ConversationRecordsHeadResult;
    type Error = outcomes::RecordReadErrorCode;
}
pub struct ConversationRecordsPage;
impl Method for ConversationRecordsPage {
    const NAME: &'static str = "conversation.recordsPage";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationRecordsPageParams;
    type Answer = dto::ConversationRecordsPageResult;
    type Error = outcomes::RecordReadErrorCode;
}
pub struct ConversationList;
impl Method for ConversationList {
    const NAME: &'static str = "conversation.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationListParams;
    type Answer = dto::ConversationListResult;
    type Error = UnlistedCode;
}
pub struct ConversationObserve;
impl Method for ConversationObserve {
    const NAME: &'static str = "conversation.observe";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationObserveParams;
    type Answer = dto::ConversationObserveResult;
    type Error = UnlistedCode;
}
pub struct ConversationSend;
impl Method for ConversationSend {
    const NAME: &'static str = "conversation.send";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationSendParams;
    type Answer = dto::ConversationReceipt;
    type Error = outcomes::ConversationErrorCode;
}
pub struct ConversationSteer;
impl Method for ConversationSteer {
    const NAME: &'static str = "conversation.steer";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationSendParams;
    type Answer = dto::ConversationReceipt;
    type Error = UnlistedCode;
}
pub struct ConversationRemove;
impl Method for ConversationRemove {
    const NAME: &'static str = "conversation.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationRemoveParams;
    type Answer = dto::ConversationMutationResult;
    type Error = ConversationRemoveError;
}
pub struct ConversationStop;
impl Method for ConversationStop {
    const NAME: &'static str = "conversation.stop";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationStopParams;
    type Answer = dto::ConversationCommandReceipt;
    type Error = UnlistedCode;
}
pub struct ConversationReceipt;
impl Method for ConversationReceipt {
    const NAME: &'static str = "conversation.receipt";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationReceiptParams;
    type Answer = dto::ConversationReceiptResult;
    type Error = UnlistedCode;
}
pub struct ConversationMessage;
impl Method for ConversationMessage {
    const NAME: &'static str = "conversation.message";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationMessageParams;
    type Answer = dto::ConversationMessageReceipt;
    type Error = UnlistedCode;
}
pub struct ConversationMessageStatus;
impl Method for ConversationMessageStatus {
    const NAME: &'static str = "conversation.messageStatus";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationMessageStatusParams;
    type Answer = dto::ConversationMessageStatusResult;
    type Error = UnlistedCode;
}
pub struct ConversationAnswer;
impl Method for ConversationAnswer {
    const NAME: &'static str = "conversation.answer";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationAnswerParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationPermissionReview;
impl Method for ConversationPermissionReview {
    const NAME: &'static str = "conversation.permissionReview";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationPermissionReviewParams;
    type Answer = dto::ConversationPermissionReviewResult;
    type Error = UnlistedCode;
}
pub struct ConversationQuestionReview;
impl Method for ConversationQuestionReview {
    const NAME: &'static str = "conversation.questionReview";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationQuestionReviewParams;
    type Answer = dto::ConversationQuestionReviewResult;
    type Error = UnlistedCode;
}
pub struct ConversationAnswerQuestion;
impl Method for ConversationAnswerQuestion {
    const NAME: &'static str = "conversation.answerQuestion";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationAnswerQuestionParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationCancel;
impl Method for ConversationCancel {
    const NAME: &'static str = "conversation.cancel";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationCancelParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationClose;
impl Method for ConversationClose {
    const NAME: &'static str = "conversation.close";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationCloseParams;
    type Answer = dto::ConversationMutationResult;
    type Error = ConversationCloseError;
}
pub struct ConversationArchive;
impl Method for ConversationArchive {
    const NAME: &'static str = "conversation.archive";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationArchiveParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationUnarchive;
impl Method for ConversationUnarchive {
    const NAME: &'static str = "conversation.unarchive";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationArchiveParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationRename;
impl Method for ConversationRename {
    const NAME: &'static str = "conversation.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationRenameParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationDecisions;
impl Method for ConversationDecisions {
    const NAME: &'static str = "conversation.decisions";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationDecisionsParams;
    type Answer = dto::ConversationDecisionsResult;
    type Error = UnlistedCode;
}
pub struct ConversationPauseAutoPick;
impl Method for ConversationPauseAutoPick {
    const NAME: &'static str = "conversation.pauseAutoPick";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationPauseAutoPickParams;
    type Answer = dto::ConversationPauseAutoPickResult;
    type Error = UnlistedCode;
}
pub struct DecisionExplain;
impl Method for DecisionExplain {
    const NAME: &'static str = "decision.explain";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionExplainParams;
    type Answer = dto::DecisionExplainResult;
    type Error = UnlistedCode;
}
pub struct DecisionLog;
impl Method for DecisionLog {
    const NAME: &'static str = "decision.log";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionLogParams;
    type Answer = dto::DecisionLogResult;
    type Error = UnlistedCode;
}
pub struct DecisionOverview;
impl Method for DecisionOverview {
    const NAME: &'static str = "decision.overview";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionOverviewParams;
    type Answer = dto::DecisionOverviewResult;
    type Error = UnlistedCode;
}
pub struct DecisionHelperSettings;
impl Method for DecisionHelperSettings {
    const NAME: &'static str = "decision.helperSettings";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionHelperSettingsParams;
    type Answer = dto::DecisionHelperSettingsState;
    type Error = UnlistedCode;
}
pub struct DecisionSetHelper;
impl Method for DecisionSetHelper {
    const NAME: &'static str = "decision.setHelper";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionSetHelperParams;
    type Answer = dto::DecisionSetHelperResult;
    type Error = UnlistedCode;
}
pub struct DecisionHelperQueue;
impl Method for DecisionHelperQueue {
    const NAME: &'static str = "decision.helperQueue";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionHelperQueueParams;
    type Answer = dto::DecisionHelperQueueResult;
    type Error = UnlistedCode;
}
pub struct DecisionShowAnyway;
impl Method for DecisionShowAnyway {
    const NAME: &'static str = "decision.showAnyway";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionShowAnywayParams;
    type Answer = dto::DecisionShowAnywayResult;
    type Error = UnlistedCode;
}
pub struct DecisionForgetNote;
impl Method for DecisionForgetNote {
    const NAME: &'static str = "decision.forgetNote";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DecisionForgetNoteParams;
    type Answer = dto::DecisionForgetNoteResult;
    type Error = UnlistedCode;
}
pub struct ProjectRules;
impl Method for ProjectRules {
    const NAME: &'static str = "project.rules";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProjectRulesParams;
    type Answer = dto::ProjectRulesResult;
    type Error = UnlistedCode;
}
pub struct RuleChange;
impl Method for RuleChange {
    const NAME: &'static str = "rule.change";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::RuleChangeParams;
    type Answer = dto::RuleChangeResult;
    type Error = UnlistedCode;
}
pub struct ConversationDelete;
impl Method for ConversationDelete {
    const NAME: &'static str = "conversation.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Deletions;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = dto::ConversationDeleteParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationReorder;
impl Method for ConversationReorder {
    const NAME: &'static str = "conversation.reorder";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationReorderParams;
    type Answer = dto::ConversationReorderResult;
    type Error = ConversationReorderError;
}
pub struct ArtifactRead;
impl Method for ArtifactRead {
    const NAME: &'static str = "artifact.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactReadParams;
    type Answer = dto::ArtifactReadResult;
    type Error = UnlistedCode;
}
pub struct ArtifactGet;
impl Method for ArtifactGet {
    const NAME: &'static str = "artifact.get";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactGetParams;
    type Answer = dto::ArtifactGetResult;
    type Error = UnlistedCode;
}
pub struct ArtifactVersions;
impl Method for ArtifactVersions {
    const NAME: &'static str = "artifact.versions";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactVersionsParams;
    type Answer = dto::ArtifactVersionsResult;
    type Error = UnlistedCode;
}
pub struct ArtifactLibrary;
impl Method for ArtifactLibrary {
    const NAME: &'static str = "artifact.library";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactLibraryParams;
    type Answer = dto::ArtifactLibraryResult;
    type Error = UnlistedCode;
}
pub struct ArtifactOpened;
impl Method for ArtifactOpened {
    const NAME: &'static str = "artifact.opened";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactOpenedParams;
    type Answer = dto::ArtifactOpenedResult;
    type Error = UnlistedCode;
}
pub struct ArtifactRevise;
impl Method for ArtifactRevise {
    const NAME: &'static str = "artifact.revise";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactReviseParams;
    type Answer = dto::ArtifactWriteResult;
    type Error = UnlistedCode;
}
pub struct ArtifactSave;
impl Method for ArtifactSave {
    const NAME: &'static str = "artifact.save";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactSaveParams;
    type Answer = dto::ArtifactSaveResult;
    type Error = UnlistedCode;
}
pub struct TabOpen;
impl Method for TabOpen {
    const NAME: &'static str = "tab.open";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TabOpenParams;
    type Answer = dto::TabOpenResult;
    type Error = dto::TabErrorCode;
}
pub struct RecordList;
impl Method for RecordList {
    const NAME: &'static str = "record.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppRecordListParams;
    type Answer = dto::AppRecordListResult;
    type Error = RecordListError;
}
pub struct RecordRead;
impl Method for RecordRead {
    const NAME: &'static str = "record.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppRecordReadParams;
    type Answer = dto::AppRecordReadResult;
    type Error = RecordReadError;
}
pub struct RecordWrite;
impl Method for RecordWrite {
    const NAME: &'static str = "record.write";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppRecordWriteParams;
    type Answer = dto::AppRecordWriteResult;
    type Error = RecordWriteError;
}
pub struct RecordDelete;
impl Method for RecordDelete {
    const NAME: &'static str = "record.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppRecordDeleteParams;
    type Answer = dto::AppRecordDeleteResult;
    type Error = RecordDeleteError;
}
pub struct ReferenceOpen;
impl Method for ReferenceOpen {
    const NAME: &'static str = "reference.open";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ReferenceOpenParams;
    type Answer = dto::ReferenceOpenResult;
    type Error = UnlistedCode;
}
pub struct ArtifactComments;
impl Method for ArtifactComments {
    const NAME: &'static str = "artifact.comments";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactCommentsParams;
    type Answer = dto::ArtifactCommentsResult;
    type Error = UnlistedCode;
}
pub struct ArtifactReplies;
impl Method for ArtifactReplies {
    const NAME: &'static str = "artifact.replies";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactRepliesParams;
    type Answer = dto::ArtifactRepliesResult;
    type Error = UnlistedCode;
}
pub struct ArtifactComment;
impl Method for ArtifactComment {
    const NAME: &'static str = "artifact.comment";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactCommentParams;
    type Answer = dto::ArtifactCommentResult;
    type Error = UnlistedCode;
}
pub struct ArtifactReply;
impl Method for ArtifactReply {
    const NAME: &'static str = "artifact.reply";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactReplyParams;
    type Answer = dto::ArtifactCommentResult;
    type Error = UnlistedCode;
}
pub struct ArtifactResolve;
impl Method for ArtifactResolve {
    const NAME: &'static str = "artifact.resolve";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactResolveParams;
    type Answer = dto::ArtifactCommentResult;
    type Error = UnlistedCode;
}
pub struct AttachmentBegin;
impl Method for AttachmentBegin {
    const NAME: &'static str = "attachment.begin";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::UploadBegins;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AttachmentBeginParams;
    type Answer = dto::AttachmentBeginResult;
    type Error = UnlistedCode;
}
pub struct AttachmentWrite;
impl Method for AttachmentWrite {
    const NAME: &'static str = "attachment.write";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AttachmentWriteParams;
    type Answer = dto::AttachmentWriteResult;
    type Error = UnlistedCode;
}
pub struct AgentAccountList;
impl Method for AgentAccountList {
    const NAME: &'static str = "agentAccount.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AgentAccountListResult;
    type Error = UnlistedCode;
}
pub struct AgentAccountAdd;
impl Method for AgentAccountAdd {
    const NAME: &'static str = "agentAccount.add";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountAddParams;
    type Answer = dto::AgentAccount;
    type Error = UnlistedCode;
}
pub struct AgentAccountRename;
impl Method for AgentAccountRename {
    const NAME: &'static str = "agentAccount.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountRenameParams;
    type Answer = dto::AgentAccount;
    type Error = UnlistedCode;
}
pub struct AgentAccountSetDefault;
impl Method for AgentAccountSetDefault {
    const NAME: &'static str = "agentAccount.setDefault";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountSetDefaultParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct AgentAccountSetKey;
impl Method for AgentAccountSetKey {
    const NAME: &'static str = "agentAccount.setKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountSetKeyParams;
    type Answer = dto::AgentAccount;
    type Error = UnlistedCode;
}
pub struct AgentAccountRemove;
impl Method for AgentAccountRemove {
    const NAME: &'static str = "agentAccount.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountRemoveParams;
    type Answer = dto::AgentAccount;
    type Error = UnlistedCode;
}
pub struct AgentAccountSignInCommand;
impl Method for AgentAccountSignInCommand {
    const NAME: &'static str = "agentAccount.signInCommand";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentAccountSignInCommandParams;
    type Answer = dto::AgentAccountSignInCommandResult;
    type Error = UnlistedCode;
}
pub struct AgentsList;
impl Method for AgentsList {
    const NAME: &'static str = "agents.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AgentsListResult;
    type Error = UnlistedCode;
}
pub struct AgentsDescribe;
impl Method for AgentsDescribe {
    const NAME: &'static str = "agents.describe";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AgentsDescribeResult;
    type Error = UnlistedCode;
}
pub struct AgentsApplyLaunchSources;
impl Method for AgentsApplyLaunchSources {
    const NAME: &'static str = "agents.applyLaunchSources";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsApplyLaunchSourcesParams;
    type Answer = dto::AgentsApplyLaunchSourcesResult;
    type Error = UnlistedCode;
}
pub struct AgentsSetLaunchSource;
impl Method for AgentsSetLaunchSource {
    const NAME: &'static str = "agents.setLaunchSource";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsSetLaunchSourceParams;
    type Answer = dto::AgentsSetLaunchSourceResult;
    type Error = UnlistedCode;
}
pub struct AgentsSetNativeHooks;
impl Method for AgentsSetNativeHooks {
    const NAME: &'static str = "agents.setNativeHooks";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsSetNativeHooksParams;
    type Answer = dto::AgentsSetNativeHooksResult;
    type Error = UnlistedCode;
}
pub struct AgentsFollow;
impl Method for AgentsFollow {
    const NAME: &'static str = "agents.follow";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsFollowParams;
    type Answer = dto::EmptyResult;
    type Error = AgentsFollowError;
}
pub struct FollowsStop;
impl Method for FollowsStop {
    const NAME: &'static str = "follows.stop";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FollowsStopParams;
    type Answer = dto::EmptyResult;
    type Error = FollowsStopError;
}
pub struct AgentsRuntimeStatus;
impl Method for AgentsRuntimeStatus {
    const NAME: &'static str = "agents.runtimeStatus";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AgentsRuntimeStatusResult;
    type Error = UnlistedCode;
}
pub struct AgentsRecheckRuntimes;
impl Method for AgentsRecheckRuntimes {
    const NAME: &'static str = "agents.recheckRuntimes";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("runtime.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsRecheckRuntimesParams;
    type Answer = dto::AgentsRecheckRuntimesResult;
    type Error = dto::AgentRuntimeCommandErrorCode;
}
pub struct AgentsSetExecutablePath;
impl Method for AgentsSetExecutablePath {
    const NAME: &'static str = "agents.setExecutablePath";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("runtime.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsSetExecutablePathParams;
    type Answer = dto::AgentsSetExecutablePathResult;
    type Error = dto::AgentRuntimeCommandErrorCode;
}
pub struct AgentsSetEnabled;
impl Method for AgentsSetEnabled {
    const NAME: &'static str = "agents.setEnabled";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("runtime.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AgentsSetEnabledParams;
    type Answer = dto::AgentsSetEnabledResult;
    type Error = dto::AgentRuntimeCommandErrorCode;
}
pub struct ConversationSetApprovalMode;
impl Method for ConversationSetApprovalMode {
    const NAME: &'static str = "conversation.setApprovalMode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationSetApprovalModeParams;
    type Answer = dto::ConversationSetApprovalModeResult;
    type Error = WithDetails<
        ConversationSetApprovalModeError,
        dto::ConversationPermissionAnswerErrorDetails,
    >;
}
pub struct ConversationSetUsageLimitAutoContinue;
impl Method for ConversationSetUsageLimitAutoContinue {
    const NAME: &'static str = "conversation.setUsageLimitAutoContinue";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationSetUsageLimitAutoContinueParams;
    type Answer = dto::ConversationSetUsageLimitAutoContinueResult;
    type Error = UnlistedCode;
}
pub struct ConversationCatalogueHead;
impl Method for ConversationCatalogueHead {
    const NAME: &'static str = "conversation.catalogueHead";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationCatalogueHeadParams;
    type Answer = dto::ConversationCatalogueHeadResult;
    type Error = outcomes::CatalogueReadErrorCode;
}
pub struct ConversationCatalogueManifest;
impl Method for ConversationCatalogueManifest {
    const NAME: &'static str = "conversation.catalogueManifest";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationCatalogueManifestParams;
    type Answer = dto::ConversationCatalogueManifestResult;
    type Error = outcomes::CatalogueReadErrorCode;
}
pub struct ConversationCatalogueResolve;
impl Method for ConversationCatalogueResolve {
    const NAME: &'static str = "conversation.catalogueResolve";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationCatalogueResolveParams;
    type Answer = dto::ConversationCatalogueResolveResult;
    type Error = outcomes::CatalogueReadErrorCode;
}
pub struct McpCallTool;
impl Method for McpCallTool {
    const NAME: &'static str = "mcp.callTool";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = dto::McpCallToolParams;
    type Answer = dto::McpCallToolResult;
    type Error = UnlistedCode;
}
pub struct McpReadResource;
impl Method for McpReadResource {
    const NAME: &'static str = "mcp.readResource";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = dto::McpReadResourceParams;
    type Answer = dto::McpReadResourceResult;
    type Error = UnlistedCode;
}
pub struct McpReleaseApp;
impl Method for McpReleaseApp {
    const NAME: &'static str = "mcp.releaseApp";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::McpReleaseAppParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct McpSendMessage;
impl Method for McpSendMessage {
    const NAME: &'static str = "mcp.sendMessage";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = dto::McpSendMessageParams;
    type Answer = dto::McpSendMessageResult;
    type Error = UnlistedCode;
}
pub struct McpUpdateModelContext;
impl Method for McpUpdateModelContext {
    const NAME: &'static str = "mcp.updateModelContext";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = dto::McpUpdateModelContextParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct McpServersList;
impl Method for McpServersList {
    const NAME: &'static str = "mcpServers.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::McpServersListResult;
    type Error = McpServersListError;
}
pub struct McpServersSave;
impl Method for McpServersSave {
    const NAME: &'static str = "mcpServers.save";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = dto::McpServersSaveParams;
    type Answer = dto::McpServersWriteResult;
    type Error = McpServersSaveError;
}
pub struct McpServersRemove;
impl Method for McpServersRemove {
    const NAME: &'static str = "mcpServers.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = dto::McpServersRemoveParams;
    type Answer = dto::McpServersWriteResult;
    type Error = McpServersRemoveError;
}
pub struct McpServersInspect;
impl Method for McpServersInspect {
    const NAME: &'static str = "mcpServers.inspect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::McpServersInspectParams;
    type Answer = dto::McpServersInspectResult;
    type Error = McpServersInspectError;
}
pub struct McpServersAuthorize;
impl Method for McpServersAuthorize {
    const NAME: &'static str = "mcpServers.authorize";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::McpServersAuthorizeParams;
    type Answer = dto::McpServersAuthorizeResult;
    type Error = McpServersAuthorizeError;
}
pub struct McpServersRevoke;
impl Method for McpServersRevoke {
    const NAME: &'static str = "mcpServers.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = dto::McpServersRevokeParams;
    type Answer = dto::McpServersRevokeResult;
    type Error = McpServersRevokeError;
}
pub struct AppsTrusted;
impl Method for AppsTrusted {
    const NAME: &'static str = "apps.trusted";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AppsTrustedResult;
    type Error = UnlistedCode;
}
pub struct AppsUntrust;
impl Method for AppsUntrust {
    const NAME: &'static str = "apps.untrust";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsUntrustParams;
    type Answer = dto::AppsUntrustResult;
    type Error = UnlistedCode;
}
pub struct AppsStarter;
impl Method for AppsStarter {
    const NAME: &'static str = "apps.starter";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsStarterParams;
    type Answer = dto::AppsPackageResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsReview;
impl Method for AppsReview {
    const NAME: &'static str = "apps.review";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsReviewParams;
    type Answer = dto::AppReview;
    type Error = dto::AppsErrorCode;
}
pub struct AppsInstall;
impl Method for AppsInstall {
    const NAME: &'static str = "apps.install";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsInstallParams;
    type Answer = dto::AppsInstallResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsUpdate;
impl Method for AppsUpdate {
    const NAME: &'static str = "apps.update";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsUpdateParams;
    type Answer = dto::AppsUpdateResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsInstalled;
impl Method for AppsInstalled {
    const NAME: &'static str = "apps.installed";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AppsInstalledResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsRead;
impl Method for AppsRead {
    const NAME: &'static str = "apps.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsReadParams;
    type Answer = dto::AppsPackageResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsCatalogue;
impl Method for AppsCatalogue {
    const NAME: &'static str = "apps.catalogue";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AppsCatalogueResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsCatalogueRead;
impl Method for AppsCatalogueRead {
    const NAME: &'static str = "apps.catalogueRead";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsCatalogueReadParams;
    type Answer = dto::AppsPackageResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsUninstall;
impl Method for AppsUninstall {
    const NAME: &'static str = "apps.uninstall";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsUninstallParams;
    type Answer = dto::AppsUninstallResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsApproveVersion;
impl Method for AppsApproveVersion {
    const NAME: &'static str = "apps.approveVersion";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("org.policy.set");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsApproveVersionParams;
    type Answer = dto::AppsApproveVersionResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsBlockSource;
impl Method for AppsBlockSource {
    const NAME: &'static str = "apps.blockSource";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("org.policy.set");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsBlockSourceParams;
    type Answer = dto::AppsBlockSourceResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsSetMounted;
impl Method for AppsSetMounted {
    const NAME: &'static str = "apps.setMounted";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsSetMountedParams;
    type Answer = dto::AppsSetMountedResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsPermissions;
impl Method for AppsPermissions {
    const NAME: &'static str = "apps.permissions";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsPermissionsParams;
    type Answer = dto::AppsPermissionsResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsSetPermission;
impl Method for AppsSetPermission {
    const NAME: &'static str = "apps.setPermission";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsSetPermissionParams;
    type Answer = dto::AppsSetPermissionResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsIssueCredential;
impl Method for AppsIssueCredential {
    const NAME: &'static str = "apps.issueCredential";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsIssueCredentialParams;
    type Answer = dto::AppsIssueCredentialResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsRevokeCredentials;
impl Method for AppsRevokeCredentials {
    const NAME: &'static str = "apps.revokeCredentials";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsRevokeCredentialsParams;
    type Answer = dto::AppsRevokeCredentialsResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsStop;
impl Method for AppsStop {
    const NAME: &'static str = "apps.stop";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsStopParams;
    type Answer = dto::AppsStopResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsTransferBegin;
impl Method for AppsTransferBegin {
    const NAME: &'static str = "apps.transferBegin";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsTransferBeginParams;
    type Answer = dto::AppsTransferBeginResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsTransferWrite;
impl Method for AppsTransferWrite {
    const NAME: &'static str = "apps.transferWrite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsTransferWriteParams;
    type Answer = dto::AppsTransferWriteResult;
    type Error = dto::AppsErrorCode;
}
pub struct AppsTransferRead;
impl Method for AppsTransferRead {
    const NAME: &'static str = "apps.transferRead";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AppsTransferReadParams;
    type Answer = dto::AppsTransferReadResult;
    type Error = dto::AppsErrorCode;
}
pub struct PhoneEndpoint;
impl Method for PhoneEndpoint {
    const NAME: &'static str = "phone.endpoint";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PhoneEndpointParams;
    type Answer = dto::PhoneDiscovery;
    type Error = dto::PairingErrorCode;
}
pub struct PhoneAuthorize;
impl Method for PhoneAuthorize {
    const NAME: &'static str = "phone.authorize";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PhoneAuthorizeParams;
    type Answer = dto::PhoneAuthorizationStatus;
    type Error = dto::PairingErrorCode;
}
pub struct PhoneStatus;
impl Method for PhoneStatus {
    const NAME: &'static str = "phone.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PhoneStatusParams;
    type Answer = dto::PhoneAuthorizationStatus;
    type Error = dto::PairingErrorCode;
}
pub struct PairingCreate;
impl Method for PairingCreate {
    const NAME: &'static str = "pairing.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingCreateParams;
    type Answer = dto::PairingCreateResult;
    type Error = dto::PairingErrorCode;
}
pub struct PairingPending;
impl Method for PairingPending {
    const NAME: &'static str = "pairing.pending";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::PairingPendingResult;
    type Error = dto::PairingErrorCode;
}
pub struct PairingStatus;
impl Method for PairingStatus {
    const NAME: &'static str = "pairing.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingInvitationParams;
    type Answer = dto::PairingOwnerStatus;
    type Error = dto::PairingErrorCode;
}
pub struct PairingApprove;
impl Method for PairingApprove {
    const NAME: &'static str = "pairing.approve";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingApproveParams;
    type Answer = dto::PairingApproveResult;
    type Error = dto::PairingErrorCode;
}
pub struct PairingDeny;
impl Method for PairingDeny {
    const NAME: &'static str = "pairing.deny";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingInvitationParams;
    type Answer = dto::PairingOwnerStatus;
    type Error = dto::PairingErrorCode;
}
pub struct PairingCancel;
impl Method for PairingCancel {
    const NAME: &'static str = "pairing.cancel";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingInvitationParams;
    type Answer = dto::PairingOwnerStatus;
    type Error = dto::PairingErrorCode;
}
pub struct PairingSetLinking;
impl Method for PairingSetLinking {
    const NAME: &'static str = "pairing.setLinking";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingSetLinkingParams;
    type Answer = dto::PairingSetLinkingResult;
    type Error = dto::PairingErrorCode;
}
pub struct PairingSetTunnel;
impl Method for PairingSetTunnel {
    const NAME: &'static str = "pairing.setTunnel";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PairingSetTunnelParams;
    type Answer = dto::PairingSetTunnelResult;
    type Error = dto::PairingErrorCode;
}
pub struct PairingTunnel;
impl Method for PairingTunnel {
    const NAME: &'static str = "pairing.tunnel";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::PairingTunnelResult;
    type Error = dto::PairingErrorCode;
}
pub struct GithubLiveEvents;
impl Method for GithubLiveEvents {
    const NAME: &'static str = "github.liveEvents";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::GithubLiveEventsParams;
    type Answer = dto::GithubConnection;
    type Error = GithubLiveEventsError;
}
pub struct GithubStatus;
impl Method for GithubStatus {
    const NAME: &'static str = "github.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = dto::GithubConnection;
    type Error = GithubStatusError;
}
pub struct GithubConnect;
impl Method for GithubConnect {
    const NAME: &'static str = "github.connect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = dto::GithubConnection;
    type Error = GithubConnectError;
}
pub struct DevicesList;
impl Method for DevicesList {
    const NAME: &'static str = "devices.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::DevicesListResult;
    type Error = UnlistedCode;
}
pub struct GithubCancel;
impl Method for GithubCancel {
    const NAME: &'static str = "github.cancel";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = dto::GithubConnection;
    type Error = GithubCancelError;
}
pub struct GithubDisconnect;
impl Method for GithubDisconnect {
    const NAME: &'static str = "github.disconnect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = dto::GithubConnection;
    type Error = GithubDisconnectError;
}
pub struct GithubRepositories;
impl Method for GithubRepositories {
    const NAME: &'static str = "github.repositories";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = NoParams;
    type Answer = dto::GithubRepositoriesResult;
    type Error = GithubRepositoriesError;
}
pub struct GithubFeed;
impl Method for GithubFeed {
    const NAME: &'static str = "github.feed";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::GithubFeedParams;
    type Answer = dto::GithubFeedResult;
    type Error = GithubFeedError;
}
pub struct GithubComments;
impl Method for GithubComments {
    const NAME: &'static str = "github.comments";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::GithubCommentsParams;
    type Answer = dto::GithubCommentsResult;
    type Error = GithubCommentsError;
}
pub struct GithubAddComment;
impl Method for GithubAddComment {
    const NAME: &'static str = "github.addComment";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::GithubAddCommentParams;
    type Answer = dto::GithubAddCommentResult;
    type Error = GithubAddCommentError;
}
pub struct GithubReactComment;
impl Method for GithubReactComment {
    const NAME: &'static str = "github.reactComment";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::GithubReactCommentParams;
    type Answer = dto::GithubReactCommentResult;
    type Error = GithubReactCommentError;
}
pub struct GithubUnreactComment;
impl Method for GithubUnreactComment {
    const NAME: &'static str = "github.unreactComment";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::GithubUnreactCommentParams;
    type Answer = dto::GithubUnreactCommentResult;
    type Error = GithubUnreactCommentError;
}
pub struct PeerEnroll;
impl Method for PeerEnroll {
    const NAME: &'static str = "peer.enroll";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PeerEnrollParams;
    type Answer = dto::PeerGateway;
    type Error = dto::PeerErrorCode;
}
pub struct PeerList;
impl Method for PeerList {
    const NAME: &'static str = "peer.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::PeerListResult;
    type Error = dto::PeerErrorCode;
}
pub struct PeerForget;
impl Method for PeerForget {
    const NAME: &'static str = "peer.forget";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PeerForgetParams;
    type Answer = dto::PeerGateway;
    type Error = dto::PeerErrorCode;
}
pub struct PeerRelay;
impl Method for PeerRelay {
    const NAME: &'static str = "peer.relay";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PeerRelayParams;
    type Answer = dto::PeerGateway;
    type Error = dto::PeerErrorCode;
}
pub struct PeerFollow;
impl Method for PeerFollow {
    const NAME: &'static str = "peer.follow";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PeerFollowParams;
    type Answer = dto::PeerFollowResult;
    type Error = dto::PeerErrorCode;
}
pub struct RemoteList;
impl Method for RemoteList {
    const NAME: &'static str = "remote.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::RemoteListResult;
    type Error = UnlistedCode;
}
pub struct RemoteAdd;
impl Method for RemoteAdd {
    const NAME: &'static str = "remote.add";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::RemoteAddParams;
    type Answer = dto::RemoteGateway;
    type Error = UnlistedCode;
}
pub struct RemoteRemove;
impl Method for RemoteRemove {
    const NAME: &'static str = "remote.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::RemoteIdParams;
    type Answer = dto::RemoteGateway;
    type Error = UnlistedCode;
}
pub struct RemoteCredential;
impl Method for RemoteCredential {
    const NAME: &'static str = "remote.credential";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::RemoteIdParams;
    type Answer = dto::RemoteCredentialResult;
    type Error = UnlistedCode;
}
pub struct GrantsFollow;
impl Method for GrantsFollow {
    const NAME: &'static str = "grants.follow";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GrantsFollowParams;
    type Answer = dto::EmptyResult;
    type Error = GrantsFollowError;
}
pub struct ConversationSubscribe;
impl Method for ConversationSubscribe {
    const NAME: &'static str = "conversation.subscribe";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationSubscribeParams;
    type Answer = dto::ConversationSubscribeResult;
    type Error = UnlistedCode;
}
pub struct ConversationSubscribeList;
impl Method for ConversationSubscribeList {
    const NAME: &'static str = "conversation.subscribeList";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationSubscribeListParams;
    type Answer = dto::ConversationSubscribeResult;
    type Error = UnlistedCode;
}
pub struct ConversationUnsubscribe;
impl Method for ConversationUnsubscribe {
    const NAME: &'static str = "conversation.unsubscribe";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationUnsubscribeParams;
    type Answer = dto::ConversationSubscribeResult;
    type Error = UnlistedCode;
}
pub struct ConversationShare;
impl Method for ConversationShare {
    const NAME: &'static str = "conversation.share";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationShareParams;
    type Answer = dto::ConversationShareResult;
    type Error = UnlistedCode;
}
pub struct ConversationUnshare;
impl Method for ConversationUnshare {
    const NAME: &'static str = "conversation.unshare";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationUnshareParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConversationShares;
impl Method for ConversationShares {
    const NAME: &'static str = "conversation.shares";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationSharesParams;
    type Answer = dto::ConversationSharesResult;
    type Error = UnlistedCode;
}
pub struct DirectoryShare;
impl Method for DirectoryShare {
    const NAME: &'static str = "directory.share";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DirectoryShareParams;
    type Answer = dto::DirectoryShareResult;
    type Error = UnlistedCode;
}
pub struct DirectoryRevoke;
impl Method for DirectoryRevoke {
    const NAME: &'static str = "directory.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DirectoryRevokeParams;
    type Answer = dto::DirectoryRevokeResult;
    type Error = UnlistedCode;
}
pub struct DirectoryGrants;
impl Method for DirectoryGrants {
    const NAME: &'static str = "directory.grants";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DirectoryGrantsParams;
    type Answer = dto::DirectoryGrantsResult;
    type Error = UnlistedCode;
}
pub struct ConversationPermissionRules;
impl Method for ConversationPermissionRules {
    const NAME: &'static str = "conversation.permissionRules";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationPermissionRulesParams;
    type Answer = dto::ConversationPermissionRulesResult;
    type Error = UnlistedCode;
}
pub struct ConversationRevokePermissionRule;
impl Method for ConversationRevokePermissionRule {
    const NAME: &'static str = "conversation.revokePermissionRule";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationRevokePermissionRuleParams;
    type Answer = dto::ConversationRevokePermissionRuleResult;
    type Error = UnlistedCode;
}
pub struct WorkspacePublish;
impl Method for WorkspacePublish {
    const NAME: &'static str = "workspace.publish";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::WorkspacePublishParams;
    type Answer = dto::WorkspacePublishResult;
    type Error = UnlistedCode;
}
pub struct WorkspaceAnswer;
impl Method for WorkspaceAnswer {
    const NAME: &'static str = "workspace.answer";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::WorkspaceAnswerParams;
    type Answer = dto::WorkspaceAnswerResult;
    type Error = UnlistedCode;
}
pub struct WorkspaceRead;
impl Method for WorkspaceRead {
    const NAME: &'static str = "workspace.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::WorkspaceReadResult;
    type Error = UnlistedCode;
}
pub struct WorkspaceArrange;
impl Method for WorkspaceArrange {
    const NAME: &'static str = "workspace.arrange";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::WorkspaceArrangeParams;
    type Answer = dto::WorkspaceControlResult;
    type Error = UnlistedCode;
}
pub struct WorkspaceClosePane;
impl Method for WorkspaceClosePane {
    const NAME: &'static str = "workspace.closePane";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::WorkspaceClosePaneParams;
    type Answer = dto::WorkspaceControlResult;
    type Error = UnlistedCode;
}
pub struct ChannelCreate;
impl Method for ChannelCreate {
    const NAME: &'static str = "channel.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelCreateParams;
    type Answer = dto::ChannelCreateResult;
    type Error = dto::ChannelErrorCode;
}
pub struct OwnerTransfer;
impl Method for OwnerTransfer {
    const NAME: &'static str = "owner.transfer";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OwnerTransferParams;
    type Answer = dto::OwnerTransferResult;
    type Error = dto::ChannelErrorCode;
}
pub struct OwnerChoices;
impl Method for OwnerChoices {
    const NAME: &'static str = "owner.choices";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::OwnerChoicesResult;
    type Error = OwnerChoicesError;
}
pub struct OwnerPeople;
impl Method for OwnerPeople {
    const NAME: &'static str = "owner.people";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OwnerPeopleParams;
    type Answer = dto::OwnerPeopleResult;
    type Error = OwnerPeopleError;
}
pub struct ChannelList;
impl Method for ChannelList {
    const NAME: &'static str = "channel.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelListParams;
    type Answer = dto::ChannelListResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelSetCoordinator;
impl Method for ChannelSetCoordinator {
    const NAME: &'static str = "channel.setCoordinator";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelSetCoordinatorParams;
    type Answer = dto::ChannelSetCoordinatorResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelSetDefaults;
impl Method for ChannelSetDefaults {
    const NAME: &'static str = "channel.setDefaults";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelSetDefaultsParams;
    type Answer = dto::ChannelSetDefaultsResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelSetHome;
impl Method for ChannelSetHome {
    const NAME: &'static str = "channel.setHome";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelSetHomeParams;
    type Answer = dto::ChannelSetHomeResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelFolderPack;
impl Method for ChannelFolderPack {
    const NAME: &'static str = "channel.folderPack";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelFolderPackParams;
    type Answer = dto::ChannelFolderPackResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelFolderRead;
impl Method for ChannelFolderRead {
    const NAME: &'static str = "channel.folderRead";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelFolderReadParams;
    type Answer = dto::ChannelFolderReadResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelIcon;
impl Method for ChannelIcon {
    const NAME: &'static str = "channel.icon";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelIconParams;
    type Answer = dto::ChannelIconResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ChannelFolderSeed;
impl Method for ChannelFolderSeed {
    const NAME: &'static str = "channel.folderSeed";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChannelFolderSeedParams;
    type Answer = dto::ChannelFolderSeedResult;
    type Error = dto::ChannelErrorCode;
}
pub struct ReplyStyleRead;
impl Method for ReplyStyleRead {
    const NAME: &'static str = "replyStyle.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ReplyStyleReadParams;
    type Answer = dto::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct ReplyStyleSet;
impl Method for ReplyStyleSet {
    const NAME: &'static str = "replyStyle.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ReplyStyleSetParams;
    type Answer = dto::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct ConversationSubscribeEvents;
impl Method for ConversationSubscribeEvents {
    const NAME: &'static str = "conversation.subscribeEvents";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationSubscribeEventsParams;
    type Answer = dto::ConversationSubscribeResult;
    type Error = UnlistedCode;
}
pub struct ConversationReadEarlier;
impl Method for ConversationReadEarlier {
    const NAME: &'static str = "conversation.readEarlier";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationReadEarlierParams;
    type Answer = dto::ConversationEarlier;
    type Error = UnlistedCode;
}
pub struct ConversationWhoami;
impl Method for ConversationWhoami {
    const NAME: &'static str = "conversation.whoami";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationWhoamiParams;
    type Answer = dto::SessionIdentity;
    type Error = UnlistedCode;
}
pub struct ConversationReadTranscript;
impl Method for ConversationReadTranscript {
    const NAME: &'static str = "conversation.readTranscript";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationReadTranscriptParams;
    type Answer = dto::TranscriptPage;
    type Error = UnlistedCode;
}
pub struct ConversationSearchTranscript;
impl Method for ConversationSearchTranscript {
    const NAME: &'static str = "conversation.searchTranscript";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationSearchTranscriptParams;
    type Answer = dto::TranscriptPage;
    type Error = UnlistedCode;
}
pub struct ConversationReadAttachment;
impl Method for ConversationReadAttachment {
    const NAME: &'static str = "conversation.readAttachment";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationReadAttachmentParams;
    type Answer = dto::TranscriptAttachmentRange;
    type Error = UnlistedCode;
}
pub struct ConversationPeek;
impl Method for ConversationPeek {
    const NAME: &'static str = "conversation.peek";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = dto::ConversationReadParams;
    type Answer = dto::ConversationPeekResult;
    type Error = UnlistedCode;
}
pub struct ConversationSetModel;
impl Method for ConversationSetModel {
    const NAME: &'static str = "conversation.setModel";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationSetModelParams;
    type Answer = dto::ConversationSetModelResult;
    type Error = WithDetails<ConversationSetModelError, dto::ConversationSelectionErrorDetails>;
}
pub struct ConversationSwitchAgent;
impl Method for ConversationSwitchAgent {
    const NAME: &'static str = "conversation.switchAgent";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationSwitchAgentParams;
    type Answer = dto::ConversationSwitchAgentResult;
    type Error = WithDetails<ConversationSwitchAgentError, dto::ConversationSelectionErrorDetails>;
}
pub struct ConversationStartFresh;
impl Method for ConversationStartFresh {
    const NAME: &'static str = "conversation.startFresh";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = dto::ConversationStartFreshParams;
    type Answer = dto::ConversationMutationResult;
    type Error = ConversationStartFreshError;
}
pub struct ConversationFork;
impl Method for ConversationFork {
    const NAME: &'static str = "conversation.fork";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationForkParams;
    type Answer = dto::ConversationCreateResult;
    type Error = UnlistedCode;
}
pub struct VaultStatus;
impl Method for VaultStatus {
    const NAME: &'static str = "vault.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultSetup;
impl Method for VaultSetup {
    const NAME: &'static str = "vault.setup";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VaultPassphraseParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultUnlock;
impl Method for VaultUnlock {
    const NAME: &'static str = "vault.unlock";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VaultPassphraseParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultChangePassphrase;
impl Method for VaultChangePassphrase {
    const NAME: &'static str = "vault.changePassphrase";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VaultPassphraseParams;
    type Answer = dto::VaultPassphraseChangeStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultMakeRecoveryCode;
impl Method for VaultMakeRecoveryCode {
    const NAME: &'static str = "vault.makeRecoveryCode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::VaultRecoveryCode;
    type Error = dto::VaultErrorCode;
}
pub struct VaultConfirmRecoveryCode;
impl Method for VaultConfirmRecoveryCode {
    const NAME: &'static str = "vault.confirmRecoveryCode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VaultRecoveryCodeParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultUnlockWithRecoveryCode;
impl Method for VaultUnlockWithRecoveryCode {
    const NAME: &'static str = "vault.unlockWithRecoveryCode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VaultRecoveryCodeParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct VaultLock;
impl Method for VaultLock {
    const NAME: &'static str = "vault.lock";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::VaultStatus;
    type Error = dto::VaultErrorCode;
}
pub struct BoatStatus;
impl Method for BoatStatus {
    const NAME: &'static str = "boat.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatSave;
impl Method for BoatSave {
    const NAME: &'static str = "boat.save";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::BoatSaveParams;
    type Answer = dto::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatSignIn;
impl Method for BoatSignIn {
    const NAME: &'static str = "boat.signIn";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatCancelSignIn;
impl Method for BoatCancelSignIn {
    const NAME: &'static str = "boat.cancelSignIn";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatDisconnect;
impl Method for BoatDisconnect {
    const NAME: &'static str = "boat.disconnect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BoatStatus;
    type Error = UnlistedCode;
}
pub struct Agent37Status;
impl Method for Agent37Status {
    const NAME: &'static str = "agent37.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::Agent37Status;
    type Error = dto::Agent37ErrorCode;
}
pub struct Agent37Save;
impl Method for Agent37Save {
    const NAME: &'static str = "agent37.save";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::Agent37SaveParams;
    type Answer = dto::Agent37Status;
    type Error = dto::Agent37ErrorCode;
}
pub struct Agent37Disconnect;
impl Method for Agent37Disconnect {
    const NAME: &'static str = "agent37.disconnect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::Agent37Status;
    type Error = dto::Agent37ErrorCode;
}
pub struct CloudRead;
impl Method for CloudRead {
    const NAME: &'static str = "cloud.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::CloudChoice;
    type Error = dto::CloudErrorCode;
}
pub struct CloudChoose;
impl Method for CloudChoose {
    const NAME: &'static str = "cloud.choose";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CloudChooseParams;
    type Answer = dto::CloudChoice;
    type Error = dto::CloudErrorCode;
}
pub struct PreviewOpen;
impl Method for PreviewOpen {
    const NAME: &'static str = "preview.open";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PreviewOpenParams;
    type Answer = Value;
    type Error = UnlistedCode;
}
pub struct CloudAwsProfiles;
impl Method for CloudAwsProfiles {
    const NAME: &'static str = "cloud.aws.profiles";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AwsProfilesResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsBegin;
impl Method for CloudAwsBegin {
    const NAME: &'static str = "cloud.aws.begin";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupBeginParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsRead;
impl Method for CloudAwsRead {
    const NAME: &'static str = "cloud.aws.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AwsSetupReadResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsPlan;
impl Method for CloudAwsPlan {
    const NAME: &'static str = "cloud.aws.plan";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupPlanParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsBack;
impl Method for CloudAwsBack {
    const NAME: &'static str = "cloud.aws.back";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupPressParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsApprove;
impl Method for CloudAwsApprove {
    const NAME: &'static str = "cloud.aws.approve";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupPressParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsRemove;
impl Method for CloudAwsRemove {
    const NAME: &'static str = "cloud.aws.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupPressParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsAgain;
impl Method for CloudAwsAgain {
    const NAME: &'static str = "cloud.aws.again";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupPressParams;
    type Answer = dto::AwsSetupResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsClose;
impl Method for CloudAwsClose {
    const NAME: &'static str = "cloud.aws.close";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupCloseParams;
    type Answer = Value;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudAwsGateway;
impl Method for CloudAwsGateway {
    const NAME: &'static str = "cloud.aws.gateway";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AwsSetupGatewayParams;
    type Answer = dto::AwsSetupGatewayResult;
    type Error = dto::AwsSetupErrorCode;
}
pub struct CloudBoxesList;
impl Method for CloudBoxesList {
    const NAME: &'static str = "cloud.boxes.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::CloudBoxesListResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesCreate;
impl Method for CloudBoxesCreate {
    const NAME: &'static str = "cloud.boxes.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = dto::CloudBoxCreateParams;
    type Answer = dto::CloudBoxCreateResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesEnsure;
impl Method for CloudBoxesEnsure {
    const NAME: &'static str = "cloud.boxes.ensure";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = dto::CloudBoxEnsureParams;
    type Answer = dto::CloudBoxCreateResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesWake;
impl Method for CloudBoxesWake {
    const NAME: &'static str = "cloud.boxes.wake";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::CloudBoxIdParams;
    type Answer = dto::CloudBoxWakeResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesSleep;
impl Method for CloudBoxesSleep {
    const NAME: &'static str = "cloud.boxes.sleep";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = dto::CloudBoxIdParams;
    type Answer = dto::CloudBoxResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesRename;
impl Method for CloudBoxesRename {
    const NAME: &'static str = "cloud.boxes.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CloudBoxRenameParams;
    type Answer = dto::CloudBoxResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct CloudBoxesDelete;
impl Method for CloudBoxesDelete {
    const NAME: &'static str = "cloud.boxes.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = dto::CloudBoxIdParams;
    type Answer = dto::CloudBoxDeleteResult;
    type Error = dto::CloudBoxErrorCode;
}
pub struct ConversationWebhookCursor;
impl Method for ConversationWebhookCursor {
    const NAME: &'static str = "conversation.webhook.cursor";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["includeSourceHead"], Duration::from_millis(40000));
    type Params = dto::ConversationWebhookCursorParams;
    type Answer = dto::ConversationWebhookCursorResult;
    type Error = UnlistedCode;
}
pub struct ConversationWebhookReset;
impl Method for ConversationWebhookReset {
    const NAME: &'static str = "conversation.webhook.reset";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationWebhookResetParams;
    type Answer = dto::ConversationWebhookResetResult;
    type Error = UnlistedCode;
}
pub struct ConversationResetSandbox;
impl Method for ConversationResetSandbox {
    const NAME: &'static str = "conversation.resetSandbox";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationResetSandboxParams;
    type Answer = dto::ConversationResetSandboxResult;
    type Error = ConversationResetSandboxError;
}
pub struct VoiceStatus;
impl Method for VoiceStatus {
    const NAME: &'static str = "voice.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::VoiceStatus;
    type Error = VoiceStatusError;
}
pub struct VoiceSaveKey;
impl Method for VoiceSaveKey {
    const NAME: &'static str = "voice.saveKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VoiceSaveKeyParams;
    type Answer = dto::VoiceStatus;
    type Error = VoiceSaveKeyError;
}
pub struct VoiceForgetKey;
impl Method for VoiceForgetKey {
    const NAME: &'static str = "voice.forgetKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::VoiceStatus;
    type Error = VoiceForgetKeyError;
}
pub struct VoiceStartCall;
impl Method for VoiceStartCall {
    const NAME: &'static str = "voice.startCall";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VoiceStartCallParams;
    type Answer = dto::VoiceCall;
    type Error = VoiceStartCallError;
}
pub struct VoiceRead;
impl Method for VoiceRead {
    const NAME: &'static str = "voice.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VoiceReadParams;
    type Answer = dto::VoiceReadResult;
    type Error = VoiceReadError;
}
pub struct VoiceRenewCall;
impl Method for VoiceRenewCall {
    const NAME: &'static str = "voice.renewCall";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VoiceCallLeaseParams;
    type Answer = dto::VoiceCallLeaseResult;
    type Error = VoiceRenewCallError;
}
pub struct VoiceEndCall;
impl Method for VoiceEndCall {
    const NAME: &'static str = "voice.endCall";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VoiceCallLeaseParams;
    type Answer = dto::EmptyResult;
    type Error = VoiceEndCallError;
}
pub struct TerminalOpen;
impl Method for TerminalOpen {
    const NAME: &'static str = "terminal.open";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalOpenParams;
    type Answer = dto::TerminalOpenResult;
    type Error = UnlistedCode;
}
pub struct TerminalList;
impl Method for TerminalList {
    const NAME: &'static str = "terminal.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::TerminalListResult;
    type Error = UnlistedCode;
}
pub struct TerminalAttach;
impl Method for TerminalAttach {
    const NAME: &'static str = "terminal.attach";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalViewParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalFocus;
impl Method for TerminalFocus {
    const NAME: &'static str = "terminal.focus";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalViewParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalFit;
impl Method for TerminalFit {
    const NAME: &'static str = "terminal.fit";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalViewParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalDetach;
impl Method for TerminalDetach {
    const NAME: &'static str = "terminal.detach";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalDetachParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalInput;
impl Method for TerminalInput {
    const NAME: &'static str = "terminal.input";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalInputParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalHistory;
impl Method for TerminalHistory {
    const NAME: &'static str = "terminal.history";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalHistoryParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalClose;
impl Method for TerminalClose {
    const NAME: &'static str = "terminal.close";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalCloseParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalRename;
impl Method for TerminalRename {
    const NAME: &'static str = "terminal.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalRenameParams;
    type Answer = dto::EmptyResult;
    type Error = UnlistedCode;
}
pub struct TerminalResumeSettings;
impl Method for TerminalResumeSettings {
    const NAME: &'static str = "terminal.resumeSettings";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::TerminalResumeState;
    type Error = UnlistedCode;
}
pub struct TerminalSetResumeSettings;
impl Method for TerminalSetResumeSettings {
    const NAME: &'static str = "terminal.setResumeSettings";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalResumeSettings;
    type Answer = dto::TerminalResumeState;
    type Error = UnlistedCode;
}
pub struct TerminalForgetSaved;
impl Method for TerminalForgetSaved {
    const NAME: &'static str = "terminal.forgetSaved";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::TerminalForgetSavedParams;
    type Answer = dto::TerminalResumeState;
    type Error = UnlistedCode;
}
pub struct IssueCreate;
impl Method for IssueCreate {
    const NAME: &'static str = "issue.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueCreateParams;
    type Answer = dto::IssueCreateResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueList;
impl Method for IssueList {
    const NAME: &'static str = "issue.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueListParams;
    type Answer = dto::IssueListResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueRead;
impl Method for IssueRead {
    const NAME: &'static str = "issue.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueReadParams;
    type Answer = dto::IssueReadResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSlot;
impl Method for IssueSlot {
    const NAME: &'static str = "issue.slot";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSlotParams;
    type Answer = dto::IssueSlotResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSlotCall;
impl Method for IssueSlotCall {
    const NAME: &'static str = "issue.slotCall";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSlotCallParams;
    type Answer = dto::IssueSlotCallResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSlotClose;
impl Method for IssueSlotClose {
    const NAME: &'static str = "issue.slotClose";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSlotCloseParams;
    type Answer = dto::EmptyResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueReadText;
impl Method for IssueReadText {
    const NAME: &'static str = "issue.readText";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueReadTextParams;
    type Answer = dto::IssueReadTextResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueUpdate;
impl Method for IssueUpdate {
    const NAME: &'static str = "issue.update";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueUpdateParams;
    type Answer = dto::IssueUpdateResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSetStatus;
impl Method for IssueSetStatus {
    const NAME: &'static str = "issue.setStatus";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSetStatusParams;
    type Answer = dto::IssueSetStatusResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueHandOff;
impl Method for IssueHandOff {
    const NAME: &'static str = "issue.handOff";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueHandOffParams;
    type Answer = dto::IssueHandOffResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSetHelper;
impl Method for IssueSetHelper {
    const NAME: &'static str = "issue.setHelper";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSetHelperParams;
    type Answer = dto::IssueSetHelperResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueComment;
impl Method for IssueComment {
    const NAME: &'static str = "issue.comment";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueCommentParams;
    type Answer = dto::IssueCommentResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueLinkExternal;
impl Method for IssueLinkExternal {
    const NAME: &'static str = "issue.linkExternal";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueLinkExternalParams;
    type Answer = dto::IssueLinkExternalResult;
    type Error = dto::IssueErrorCode;
}
pub struct ChangesRead;
impl Method for ChangesRead {
    const NAME: &'static str = "changes.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChangesReadParams;
    type Answer = dto::ChangesReadResult;
    type Error = dto::ChangesErrorCode;
}
pub struct ChangesFile;
impl Method for ChangesFile {
    const NAME: &'static str = "changes.file";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChangesFileParams;
    type Answer = dto::ChangesFileResult;
    type Error = dto::ChangesErrorCode;
}
pub struct ChangesGuideRead;
impl Method for ChangesGuideRead {
    const NAME: &'static str = "changes.guide.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChangesGuideReadParams;
    type Answer = dto::ChangesGuideReadResult;
    type Error = dto::ChangesErrorCode;
}
pub struct ChangesGuideSet;
impl Method for ChangesGuideSet {
    const NAME: &'static str = "changes.guide.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ChangesGuideSetParams;
    type Answer = dto::ChangesGuideSetResult;
    type Error = dto::ChangesErrorCode;
}
pub struct IssueReadSource;
impl Method for IssueReadSource {
    const NAME: &'static str = "issue.readSource";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueReadSourceParams;
    type Answer = dto::IssueSourceResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSetSource;
impl Method for IssueSetSource {
    const NAME: &'static str = "issue.setSource";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSetSourceParams;
    type Answer = dto::IssueSourceResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueSync;
impl Method for IssueSync {
    const NAME: &'static str = "issue.sync";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueSyncParams;
    type Answer = dto::IssueSyncResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueReadGithub;
impl Method for IssueReadGithub {
    const NAME: &'static str = "issue.readGithub";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueReadGithubParams;
    type Answer = dto::IssueReadGithubResult;
    type Error = dto::IssueErrorCode;
}
pub struct IssueFollow;
impl Method for IssueFollow {
    const NAME: &'static str = "issue.follow";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueFollowParams;
    type Answer = dto::EmptyResult;
    type Error = IssueFollowError;
}
pub struct IssueChildren;
impl Method for IssueChildren {
    const NAME: &'static str = "issue.children";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::IssueChildrenParams;
    type Answer = dto::IssueChildrenResult;
    type Error = dto::IssueErrorCode;
}
pub struct ShareGrant;
impl Method for ShareGrant {
    const NAME: &'static str = "share.grant";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareGrantParams;
    type Answer = dto::ShareChangeResult;
    type Error = dto::ShareErrorCode;
}
pub struct ShareRevoke;
impl Method for ShareRevoke {
    const NAME: &'static str = "share.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareRevokeParams;
    type Answer = dto::ShareChangeResult;
    type Error = dto::ShareErrorCode;
}
pub struct ShareList;
impl Method for ShareList {
    const NAME: &'static str = "share.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareListParams;
    type Answer = dto::ShareListResult;
    type Error = dto::ShareErrorCode;
}
pub struct ShareReceived;
impl Method for ShareReceived {
    const NAME: &'static str = "share.received";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareReceivedParams;
    type Answer = dto::ShareReceivedResult;
    type Error = dto::ShareErrorCode;
}
pub struct ShareChats;
impl Method for ShareChats {
    const NAME: &'static str = "share.chats";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareChatsParams;
    type Answer = dto::ShareChatsResult;
    type Error = dto::ShareErrorCode;
}
pub struct ShareCandidates;
impl Method for ShareCandidates {
    const NAME: &'static str = "share.candidates";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareCandidatesParams;
    type Answer = dto::ShareCandidatesResult;
    type Error = dto::ShareErrorCode;
}
pub struct OrgKeys;
impl Method for OrgKeys {
    const NAME: &'static str = "org.keys";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::OrgKeysResult;
    type Error = OrgKeysError;
}
pub struct OrgAttestGateway;
impl Method for OrgAttestGateway {
    const NAME: &'static str = "org.attestGateway";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OrgAttestGatewayParams;
    type Answer = dto::OrgStatementResult;
    type Error = OrgAttestGatewayError;
}
pub struct OrgAttestSession;
impl Method for OrgAttestSession {
    const NAME: &'static str = "org.attestSession";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OrgAttestSessionParams;
    type Answer = dto::OrgStatementResult;
    type Error = OrgAttestSessionError;
}
pub struct ShareOffer;
impl Method for ShareOffer {
    const NAME: &'static str = "share.offer";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareOfferParams;
    type Answer = dto::ShareOfferResult;
    type Error = ShareOfferError;
}
pub struct ShareOfferRevoke;
impl Method for ShareOfferRevoke {
    const NAME: &'static str = "share.offerRevoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareOfferRevokeParams;
    type Answer = dto::EmptyResult;
    type Error = ShareOfferRevokeError;
}
pub struct ShareOffers;
impl Method for ShareOffers {
    const NAME: &'static str = "share.offers";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ShareOffersParams;
    type Answer = dto::ShareOffersResult;
    type Error = ShareOffersError;
}
pub struct OrgLink;
impl Method for OrgLink {
    const NAME: &'static str = "org.link";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OrgLinkParams;
    type Answer = dto::OrgLinkStatusResult;
    type Error = OrgLinkError;
}
pub struct OrgGatewayProof;
impl Method for OrgGatewayProof {
    const NAME: &'static str = "org.gatewayProof";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OrgGatewayProofParams;
    type Answer = dto::OrgGatewayProofResult;
    type Error = OrgGatewayProofError;
}
pub struct OrgUnlink;
impl Method for OrgUnlink {
    const NAME: &'static str = "org.unlink";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::OrgUnlinkResult;
    type Error = OrgUnlinkError;
}
pub struct EnterpriseStatus;
impl Method for EnterpriseStatus {
    const NAME: &'static str = "enterprise.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::EnterpriseStatusResult;
    type Error = EnterpriseStatusError;
}
pub struct EnterpriseLeave;
impl Method for EnterpriseLeave {
    const NAME: &'static str = "enterprise.leave";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::EnterpriseLeaveResult;
    type Error = EnterpriseLeaveError;
}
pub struct EnterpriseInspectInvite;
impl Method for EnterpriseInspectInvite {
    const NAME: &'static str = "enterprise.inspectInvite";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseTokenParams;
    type Answer = dto::EnterpriseInspectInviteResult;
    type Error = EnterpriseInspectInviteError;
}
pub struct EnterpriseJoin;
impl Method for EnterpriseJoin {
    const NAME: &'static str = "enterprise.join";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::EnterpriseTokenParams;
    type Answer = dto::EnterpriseJoinResult;
    type Error = EnterpriseJoinError;
}
pub struct EnterpriseRepin;
impl Method for EnterpriseRepin {
    const NAME: &'static str = "enterprise.repin";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::EnterpriseTokenParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseRepinError;
}
pub struct EnterpriseInvites;
impl Method for EnterpriseInvites {
    const NAME: &'static str = "enterprise.invites";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::EnterpriseInvitesResult;
    type Error = EnterpriseInvitesError;
}
pub struct EnterprisePrepareAdmin;
impl Method for EnterprisePrepareAdmin {
    const NAME: &'static str = "enterprise.prepareAdmin";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePrepareAdminParams;
    type Answer = dto::EnterprisePrepareAdminResult;
    type Error = EnterprisePrepareAdminError;
}
pub struct EnterpriseInvite;
impl Method for EnterpriseInvite {
    const NAME: &'static str = "enterprise.invite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseInviteParams;
    type Answer = dto::EnterpriseInviteResult;
    type Error = EnterpriseInviteError;
}
pub struct EnterpriseWithdrawInvite;
impl Method for EnterpriseWithdrawInvite {
    const NAME: &'static str = "enterprise.withdrawInvite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseWithdrawInviteParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseWithdrawInviteError;
}
pub struct EnterpriseRemoveOrg;
impl Method for EnterpriseRemoveOrg {
    const NAME: &'static str = "enterprise.removeOrg";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseRemoveOrgParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseRemoveOrgError;
}
pub struct EnterpriseSetPolicy;
impl Method for EnterpriseSetPolicy {
    const NAME: &'static str = "enterprise.setPolicy";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseSetPolicyParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseSetPolicyError;
}
pub struct EnterpriseSetIdentity;
impl Method for EnterpriseSetIdentity {
    const NAME: &'static str = "enterprise.setIdentity";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseSetIdentityParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseSetIdentityError;
}
pub struct EnterpriseAdminsSet;
impl Method for EnterpriseAdminsSet {
    const NAME: &'static str = "enterprise.admins.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterpriseAdminsSetParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterpriseAdminsSetError;
}
pub struct EnterprisePersonRename;
impl Method for EnterprisePersonRename {
    const NAME: &'static str = "enterprise.person.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePersonRenameParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterprisePersonRenameError;
}
pub struct EnterprisePersonSuspend;
impl Method for EnterprisePersonSuspend {
    const NAME: &'static str = "enterprise.person.suspend";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePersonStandingParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterprisePersonSuspendError;
}
pub struct EnterprisePersonRemove;
impl Method for EnterprisePersonRemove {
    const NAME: &'static str = "enterprise.person.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePersonStandingParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterprisePersonRemoveError;
}
pub struct EnterprisePersonRestore;
impl Method for EnterprisePersonRestore {
    const NAME: &'static str = "enterprise.person.restore";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePersonStandingParams;
    type Answer = dto::EnterpriseRevisionResult;
    type Error = EnterprisePersonRestoreError;
}
pub struct EnterprisePeople;
impl Method for EnterprisePeople {
    const NAME: &'static str = "enterprise.people";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::EnterprisePeopleParams;
    type Answer = dto::EnterprisePeopleResult;
    type Error = EnterprisePeopleError;
}
pub struct OrgPolicyGet;
impl Method for OrgPolicyGet {
    const NAME: &'static str = "org.policy.get";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::OrgPolicyGetResult;
    type Error = OrgPolicyGetError;
}
pub struct OrgPolicySet;
impl Method for OrgPolicySet {
    const NAME: &'static str = "org.policy.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("org.policy.set");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::OrgPolicySetParams;
    type Answer = dto::OrgPolicySetResult;
    type Error = OrgPolicySetError;
}
pub struct DirectorySearch;
impl Method for DirectorySearch {
    const NAME: &'static str = "directory.search";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DirectorySearchParams;
    type Answer = dto::DirectorySearchResult;
    type Error = DirectorySearchError;
}
pub struct DirectoryTeams;
impl Method for DirectoryTeams {
    const NAME: &'static str = "directory.teams";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DirectoryTeamsParams;
    type Answer = dto::DirectoryTeamsResult;
    type Error = DirectoryTeamsError;
}
pub struct OrgLinkStatus;
impl Method for OrgLinkStatus {
    const NAME: &'static str = "org.linkStatus";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::OrgLinkStatusResult;
    type Error = OrgLinkStatusError;
}
pub struct GuestRefresh;
impl Method for GuestRefresh {
    const NAME: &'static str = "guest.refresh";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sharing.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GuestRefreshParams;
    type Answer = dto::GuestRefreshResult;
    type Error = dto::GuestErrorCode;
}
pub struct GuestKey;
impl Method for GuestKey {
    const NAME: &'static str = "guest.key";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::GuestKeyResult;
    type Error = GuestKeyError;
}
pub struct GuestDial;
impl Method for GuestDial {
    const NAME: &'static str = "guest.dial";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GuestDialParams;
    type Answer = dto::GuestDialResult;
    type Error = GuestDialError;
}
pub struct GuestHangUp;
impl Method for GuestHangUp {
    const NAME: &'static str = "guest.hangUp";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GuestHangUpParams;
    type Answer = dto::EmptyResult;
    type Error = GuestHangUpError;
}
pub struct VisitorStatement;
impl Method for VisitorStatement {
    const NAME: &'static str = "visitor.statement";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.visit");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::VisitorStatementParams;
    type Answer = dto::VisitorStatementResult;
    type Error = UnlistedCode;
}
pub struct BudgetList;
impl Method for BudgetList {
    const NAME: &'static str = "budget.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("budget.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::BudgetListResult;
    type Error = dto::BudgetErrorCode;
}
pub struct BudgetSet;
impl Method for BudgetSet {
    const NAME: &'static str = "budget.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("budget.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::BudgetSetParams;
    type Answer = dto::BudgetChangeResult;
    type Error = dto::BudgetErrorCode;
}
pub struct BudgetRemove;
impl Method for BudgetRemove {
    const NAME: &'static str = "budget.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("budget.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::BudgetRemoveParams;
    type Answer = dto::BudgetChangeResult;
    type Error = dto::BudgetErrorCode;
}
pub struct ModelUsageList;
impl Method for ModelUsageList {
    const NAME: &'static str = "modelUsage.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ModelUsageListParams;
    type Answer = dto::ModelUsageListResult;
    type Error = dto::BudgetErrorCode;
}
pub struct UsageSummary;
impl Method for UsageSummary {
    const NAME: &'static str = "usage.summary";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::UsageSummaryParams;
    type Answer = dto::UsageSummaryResult;
    type Error = dto::BudgetErrorCode;
}
pub struct ModelAccountGet;
impl Method for ModelAccountGet {
    const NAME: &'static str = "modelAccount.get";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ModelAccountParams;
    type Answer = dto::ModelAccountView;
    type Error = dto::ModelAccountErrorCode;
}
pub struct ModelAccountSetKey;
impl Method for ModelAccountSetKey {
    const NAME: &'static str = "modelAccount.setKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ModelAccountSetKeyParams;
    type Answer = dto::ModelAccountChangeResult;
    type Error = dto::ModelAccountErrorCode;
}
pub struct ModelAccountClearKey;
impl Method for ModelAccountClearKey {
    const NAME: &'static str = "modelAccount.clearKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ModelAccountClearKeyParams;
    type Answer = dto::ModelAccountChangeResult;
    type Error = dto::ModelAccountErrorCode;
}
pub struct ProfileList;
impl Method for ProfileList {
    const NAME: &'static str = "profile.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProfileListParams;
    type Answer = dto::ProfileListResult;
    type Error = dto::ProfileErrorCode;
}
pub struct ProfileSave;
impl Method for ProfileSave {
    const NAME: &'static str = "profile.save";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProfileSaveParams;
    type Answer = dto::ProfileChangeResult;
    type Error = dto::ProfileErrorCode;
}
pub struct ProfileRemove;
impl Method for ProfileRemove {
    const NAME: &'static str = "profile.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProfileRemoveParams;
    type Answer = dto::ProfileChangeResult;
    type Error = dto::ProfileErrorCode;
}
pub struct ProfileAttachConnector;
impl Method for ProfileAttachConnector {
    const NAME: &'static str = "profile.attachConnector";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProfileConnectorParams;
    type Answer = dto::ProfileChangeResult;
    type Error = dto::ProfileErrorCode;
}
pub struct ProfileDetachConnector;
impl Method for ProfileDetachConnector {
    const NAME: &'static str = "profile.detachConnector";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ProfileConnectorParams;
    type Answer = dto::ProfileChangeResult;
    type Error = dto::ProfileErrorCode;
}
pub struct ConnectorList;
impl Method for ConnectorList {
    const NAME: &'static str = "connector.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConnectorListParams;
    type Answer = dto::ConnectorListResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct ConnectorCreate;
impl Method for ConnectorCreate {
    const NAME: &'static str = "connector.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConnectorCreateParams;
    type Answer = dto::ConnectorChangeResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct ConnectorRemove;
impl Method for ConnectorRemove {
    const NAME: &'static str = "connector.remove";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConnectorRefParams;
    type Answer = dto::ConnectorChangeResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct ConversationSetProfile;
impl Method for ConversationSetProfile {
    const NAME: &'static str = "conversation.setProfile";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConversationSetProfileParams;
    type Answer = dto::ConversationMutationResult;
    type Error = UnlistedCode;
}
pub struct ConnectorAuthorize;
impl Method for ConnectorAuthorize {
    const NAME: &'static str = "connector.authorize";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConnectorRefParams;
    type Answer = dto::ConnectorAuthorizeResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct ConnectorRevoke;
impl Method for ConnectorRevoke {
    const NAME: &'static str = "connector.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ConnectorRefParams;
    type Answer = dto::ConnectorChangeResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct GithubAppRead;
impl Method for GithubAppRead {
    const NAME: &'static str = "githubApp.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GithubAppReadParams;
    type Answer = dto::GithubAppReadResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct GithubAppRegister;
impl Method for GithubAppRegister {
    const NAME: &'static str = "githubApp.register";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("organization.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::GithubAppRegisterParams;
    type Answer = dto::GithubAppRegisterResult;
    type Error = dto::ConnectorErrorCode;
}
pub struct NessaCloudStatus;
impl Method for NessaCloudStatus {
    const NAME: &'static str = "nessaCloud.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudStatus;
    type Error = dto::NessaCloudErrorCode;
}
pub struct NessaCloudSignIn;
impl Method for NessaCloudSignIn {
    const NAME: &'static str = "nessaCloud.signIn";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudStatus;
    type Error = dto::NessaCloudErrorCode;
}
pub struct NessaCloudCancelSignIn;
impl Method for NessaCloudCancelSignIn {
    const NAME: &'static str = "nessaCloud.cancelSignIn";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudStatus;
    type Error = dto::NessaCloudErrorCode;
}
pub struct NessaCloudDisconnect;
impl Method for NessaCloudDisconnect {
    const NAME: &'static str = "nessaCloud.disconnect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudStatus;
    type Error = dto::NessaCloudErrorCode;
}
pub struct NessaCloudHooksList;
impl Method for NessaCloudHooksList {
    const NAME: &'static str = "nessaCloudHooks.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudHooksListResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksCreate;
impl Method for NessaCloudHooksCreate {
    const NAME: &'static str = "nessaCloudHooks.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::NessaCloudHookCreateParams;
    type Answer = dto::NessaCloudHookCreateResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksRevoke;
impl Method for NessaCloudHooksRevoke {
    const NAME: &'static str = "nessaCloudHooks.revoke";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::NessaCloudHookRevokeParams;
    type Answer = dto::NessaCloudHooksListResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksQuota;
impl Method for NessaCloudHooksQuota {
    const NAME: &'static str = "nessaCloudHooks.quota";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudHooksQuotaResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksDeadLetters;
impl Method for NessaCloudHooksDeadLetters {
    const NAME: &'static str = "nessaCloudHooks.deadLetters";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::NessaCloudDeadLettersResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksDismissDeadLetter;
impl Method for NessaCloudHooksDismissDeadLetter {
    const NAME: &'static str = "nessaCloudHooks.dismissDeadLetter";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::NessaCloudDismissDeadLetterParams;
    type Answer = dto::NessaCloudDeadLettersResult;
    type Error = dto::NessaCloudHooksErrorCode;
}
pub struct ArtifactCreate;
impl Method for ArtifactCreate {
    const NAME: &'static str = "artifact.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactCreateParams;
    type Answer = dto::ArtifactPlacement;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactRename;
impl Method for ArtifactRename {
    const NAME: &'static str = "artifact.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactRenameParams;
    type Answer = dto::ArtifactPlacement;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactMove;
impl Method for ArtifactMove {
    const NAME: &'static str = "artifact.move";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactMoveParams;
    type Answer = dto::ArtifactPlacement;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactDelete;
impl Method for ArtifactDelete {
    const NAME: &'static str = "artifact.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactDeleteParams;
    type Answer = dto::LibraryChangeResult;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactChats;
impl Method for ArtifactChats {
    const NAME: &'static str = "artifact.chats";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactChatsParams;
    type Answer = dto::ArtifactChatsResult;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactLink;
impl Method for ArtifactLink {
    const NAME: &'static str = "artifact.link";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactLinkParams;
    type Answer = dto::LibraryChangeResult;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactUnlink;
impl Method for ArtifactUnlink {
    const NAME: &'static str = "artifact.unlink";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactLinkParams;
    type Answer = dto::LibraryChangeResult;
    type Error = dto::LibraryErrorCode;
}
pub struct ArtifactFollow;
impl Method for ArtifactFollow {
    const NAME: &'static str = "artifact.follow";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::ArtifactFollowParams;
    type Answer = dto::EmptyResult;
    type Error = ArtifactFollowError;
}
pub struct FolderList;
impl Method for FolderList {
    const NAME: &'static str = "folder.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FolderListParams;
    type Answer = dto::FolderListResult;
    type Error = FolderListError;
}
pub struct FolderCreate;
impl Method for FolderCreate {
    const NAME: &'static str = "folder.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FolderCreateParams;
    type Answer = dto::FolderChangeResult;
    type Error = FolderCreateError;
}
pub struct FolderRename;
impl Method for FolderRename {
    const NAME: &'static str = "folder.rename";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FolderRenameParams;
    type Answer = dto::FolderChangeResult;
    type Error = FolderRenameError;
}
pub struct FolderMove;
impl Method for FolderMove {
    const NAME: &'static str = "folder.move";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FolderMoveParams;
    type Answer = dto::FolderChangeResult;
    type Error = FolderMoveError;
}
pub struct FolderDelete;
impl Method for FolderDelete {
    const NAME: &'static str = "folder.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::FolderDeleteParams;
    type Answer = dto::LibraryChangeResult;
    type Error = FolderDeleteError;
}
pub struct DocJoin;
impl Method for DocJoin {
    const NAME: &'static str = "doc.join";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocJoinParams;
    type Answer = dto::DocJoinResult;
    type Error = dto::DocErrorCode;
}
pub struct DocKeep;
impl Method for DocKeep {
    const NAME: &'static str = "doc.keep";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocKeepParams;
    type Answer = dto::DocKeepResult;
    type Error = dto::DocErrorCode;
}
pub struct DocPersonKey;
impl Method for DocPersonKey {
    const NAME: &'static str = "doc.personKey";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::DocPersonKeyResult;
    type Error = dto::DocErrorCode;
}
pub struct DocPart;
impl Method for DocPart {
    const NAME: &'static str = "doc.part";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocPartParams;
    type Answer = dto::DocPartResult;
    type Error = dto::DocErrorCode;
}
pub struct DocChange;
impl Method for DocChange {
    const NAME: &'static str = "doc.change";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocChangeParams;
    type Answer = dto::DocChangeResult;
    type Error = dto::DocErrorCode;
}
pub struct DocPresence;
impl Method for DocPresence {
    const NAME: &'static str = "doc.presence";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocPresenceParams;
    type Answer = dto::EmptyResult;
    type Error = dto::DocErrorCode;
}
pub struct DocDone;
impl Method for DocDone {
    const NAME: &'static str = "doc.done";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocDoneParams;
    type Answer = dto::DocDoneResult;
    type Error = dto::DocErrorCode;
}
pub struct DocLeave;
impl Method for DocLeave {
    const NAME: &'static str = "doc.leave";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::DocLeaveParams;
    type Answer = dto::EmptyResult;
    type Error = dto::DocErrorCode;
}
pub struct PageList;
impl Method for PageList {
    const NAME: &'static str = "page.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageListParams;
    type Answer = dto::PageListResult;
    type Error = dto::PageErrorCode;
}
pub struct PageFind;
impl Method for PageFind {
    const NAME: &'static str = "page.find";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageFindParams;
    type Answer = dto::PageFindResult;
    type Error = dto::PageErrorCode;
}
pub struct PageRead;
impl Method for PageRead {
    const NAME: &'static str = "page.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageReadParams;
    type Answer = dto::PageResult;
    type Error = dto::PageErrorCode;
}
pub struct PageReleases;
impl Method for PageReleases {
    const NAME: &'static str = "page.releases";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageReleasesParams;
    type Answer = dto::PageReleasesResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSaves;
impl Method for PageSaves {
    const NAME: &'static str = "page.saves";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageSavesParams;
    type Answer = dto::PageSavesResult;
    type Error = dto::PageErrorCode;
}
pub struct PageVisits;
impl Method for PageVisits {
    const NAME: &'static str = "page.visits";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageVisitsParams;
    type Answer = dto::PageVisitsResult;
    type Error = dto::PageErrorCode;
}
pub struct PagePublish;
impl Method for PagePublish {
    const NAME: &'static str = "page.publish";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::PagePublishParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageRestore;
impl Method for PageRestore {
    const NAME: &'static str = "page.restore";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageRestoreParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageRestoreSave;
impl Method for PageRestoreSave {
    const NAME: &'static str = "page.restoreSave";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageRestoreSaveParams;
    type Answer = dto::PageRestoreSaveResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSetAccess;
impl Method for PageSetAccess {
    const NAME: &'static str = "page.setAccess";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::PageSetAccessParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSetOptions;
impl Method for PageSetOptions {
    const NAME: &'static str = "page.setOptions";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageSetOptionsParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSetLive;
impl Method for PageSetLive {
    const NAME: &'static str = "page.setLive";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageSetLiveParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSetServerUnlock;
impl Method for PageSetServerUnlock {
    const NAME: &'static str = "page.setServerUnlock";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageSetServerUnlockParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageTakeDown;
impl Method for PageTakeDown {
    const NAME: &'static str = "page.takeDown";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageTakeDownParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageDelete;
impl Method for PageDelete {
    const NAME: &'static str = "page.delete";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageDeleteParams;
    type Answer = dto::PageDeleteResult;
    type Error = dto::PageErrorCode;
}
pub struct PageInvite;
impl Method for PageInvite {
    const NAME: &'static str = "page.invite";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageInviteParams;
    type Answer = dto::PagePersonResult;
    type Error = dto::PageErrorCode;
}
pub struct PageSetRole;
impl Method for PageSetRole {
    const NAME: &'static str = "page.setRole";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageSetRoleParams;
    type Answer = dto::PagePersonResult;
    type Error = dto::PageErrorCode;
}
pub struct PageRemovePerson;
impl Method for PageRemovePerson {
    const NAME: &'static str = "page.removePerson";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageRemovePersonParams;
    type Answer = dto::PageRemovePersonResult;
    type Error = dto::PageErrorCode;
}
pub struct PagePublishDraft;
impl Method for PagePublishDraft {
    const NAME: &'static str = "page.publishDraft";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::PagePublishDraftParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PageCloseDraft;
impl Method for PageCloseDraft {
    const NAME: &'static str = "page.closeDraft";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageCloseDraftParams;
    type Answer = dto::PageChangeResult;
    type Error = dto::PageErrorCode;
}
pub struct PagePeople;
impl Method for PagePeople {
    const NAME: &'static str = "page.people";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PagePeopleParams;
    type Answer = dto::PagePeopleResult;
    type Error = dto::PageErrorCode;
}
pub struct PageCopy;
impl Method for PageCopy {
    const NAME: &'static str = "page.copy";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::PageCopyParams;
    type Answer = dto::PageArtifactResult;
    type Error = dto::PageErrorCode;
}
pub struct PageCheckOut;
impl Method for PageCheckOut {
    const NAME: &'static str = "page.checkOut";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = dto::PageCheckOutParams;
    type Answer = dto::PageArtifactResult;
    type Error = dto::PageErrorCode;
}
pub struct PageStanding;
impl Method for PageStanding {
    const NAME: &'static str = "page.standing";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::PageStandingParams;
    type Answer = dto::PageStandingResult;
    type Error = dto::PageErrorCode;
}
pub struct CopiesStatus;
impl Method for CopiesStatus {
    const NAME: &'static str = "copies.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::CopiesStatus;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesSet;
impl Method for CopiesSet {
    const NAME: &'static str = "copies.set";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesSetParams;
    type Answer = dto::CopiesChangeResult;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesSetArtifact;
impl Method for CopiesSetArtifact {
    const NAME: &'static str = "copies.setArtifact";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesSetArtifactParams;
    type Answer = dto::CopiesChangeResult;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesComputers;
impl Method for CopiesComputers {
    const NAME: &'static str = "copies.computers";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesComputersParams;
    type Answer = dto::CopiesComputersResult;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesList;
impl Method for CopiesList {
    const NAME: &'static str = "copies.list";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesListParams;
    type Answer = dto::CopiesListResult;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesFind;
impl Method for CopiesFind {
    const NAME: &'static str = "copies.find";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesFindParams;
    type Answer = dto::CopiesFindResult;
    type Error = dto::CopiesErrorCode;
}
pub struct CopiesRead;
impl Method for CopiesRead {
    const NAME: &'static str = "copies.read";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::CopiesReadParams;
    type Answer = dto::CopiesReadResult;
    type Error = dto::CopiesErrorCode;
}
pub struct AccountKeyStatus;
impl Method for AccountKeyStatus {
    const NAME: &'static str = "accountKey.status";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::AccountKeyStatus;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyCreate;
impl Method for AccountKeyCreate {
    const NAME: &'static str = "accountKey.create";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyRequestParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyRequestApproval;
impl Method for AccountKeyRequestApproval {
    const NAME: &'static str = "accountKey.requestApproval";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyRequestParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyConfirmRequest;
impl Method for AccountKeyConfirmRequest {
    const NAME: &'static str = "accountKey.confirmRequest";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyConfirmParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyCancelRequest;
impl Method for AccountKeyCancelRequest {
    const NAME: &'static str = "accountKey.cancelRequest";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyRequestParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyApprovals;
impl Method for AccountKeyApprovals {
    const NAME: &'static str = "accountKey.approvals";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyApprovalsParams;
    type Answer = dto::AccountKeyApprovalsResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyApprove;
impl Method for AccountKeyApprove {
    const NAME: &'static str = "accountKey.approve";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyApproveParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyDeny;
impl Method for AccountKeyDeny {
    const NAME: &'static str = "accountKey.deny";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyDenyParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyRecover;
impl Method for AccountKeyRecover {
    const NAME: &'static str = "accountKey.recover";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyRecoverParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyDevices;
impl Method for AccountKeyDevices {
    const NAME: &'static str = "accountKey.devices";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyDevicesParams;
    type Answer = dto::AccountKeyDevicesResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyRemoveDevice;
impl Method for AccountKeyRemoveDevice {
    const NAME: &'static str = "accountKey.removeDevice";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyRemoveDeviceParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyReplaceCode;
impl Method for AccountKeyReplaceCode {
    const NAME: &'static str = "accountKey.replaceCode";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyReplaceCodeParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyAcceptReplaced;
impl Method for AccountKeyAcceptReplaced {
    const NAME: &'static str = "accountKey.acceptReplaced";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyAcceptReplacedParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeySetServerAccess;
impl Method for AccountKeySetServerAccess {
    const NAME: &'static str = "accountKey.setServerAccess";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeySetServerAccessParams;
    type Answer = dto::AccountKeyChangeResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct AccountKeyUnlocks;
impl Method for AccountKeyUnlocks {
    const NAME: &'static str = "accountKey.unlocks";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = dto::AccountKeyUnlocksParams;
    type Answer = dto::AccountKeyUnlocksResult;
    type Error = dto::AccountKeyErrorCode;
}
pub struct NessaCloudUsage;
impl Method for NessaCloudUsage {
    const NAME: &'static str = "nessaCloud.usage";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = dto::CloudUsage;
    type Error = dto::CloudUsageErrorCode;
}
pub struct ComputeAccounts;
impl Method for ComputeAccounts {
    const NAME: &'static str = "compute.accounts";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = dto::ComputeAccounts;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeConnect;
impl Method for ComputeConnect {
    const NAME: &'static str = "compute.connect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeConnectParams;
    type Answer = dto::ComputeAccounts;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeDisconnect;
impl Method for ComputeDisconnect {
    const NAME: &'static str = "compute.disconnect";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeDisconnectParams;
    type Answer = dto::ComputeAccounts;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeOffers;
impl Method for ComputeOffers {
    const NAME: &'static str = "compute.offers";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeCloudParams;
    type Answer = dto::ComputeOffers;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeGroups;
impl Method for ComputeGroups {
    const NAME: &'static str = "compute.groups";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeCloudParams;
    type Answer = dto::ComputeGroups;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeGroup;
impl Method for ComputeGroup {
    const NAME: &'static str = "compute.group";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeGroupParams;
    type Answer = dto::ComputeGroup;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeStart;
impl Method for ComputeStart {
    const NAME: &'static str = "compute.start";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = dto::ComputeStartParams;
    type Answer = dto::ComputeGroup;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeStop;
impl Method for ComputeStop {
    const NAME: &'static str = "compute.stop";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeGroupParams;
    type Answer = dto::ComputeStopResult;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeAddresses;
impl Method for ComputeAddresses {
    const NAME: &'static str = "compute.addresses";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = dto::ComputeGroupParams;
    type Answer = dto::ComputeAddresses;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeRun;
impl Method for ComputeRun {
    const NAME: &'static str = "compute.run";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Plus("seconds", Duration::from_millis(150000));
    type Params = dto::ComputeRunParams;
    type Answer = dto::ComputeRunResult;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeStartJob;
impl Method for ComputeStartJob {
    const NAME: &'static str = "compute.startJob";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeStartJobParams;
    type Answer = dto::EmptyResult;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeReadJob;
impl Method for ComputeReadJob {
    const NAME: &'static str = "compute.readJob";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeReadJobParams;
    type Answer = dto::ComputeJobRead;
    type Error = dto::ComputeErrorCode;
}
pub struct ComputeStopJob;
impl Method for ComputeStopJob {
    const NAME: &'static str = "compute.stopJob";
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = dto::ComputeJobParams;
    type Answer = dto::EmptyResult;
    type Error = dto::ComputeErrorCode;
}
