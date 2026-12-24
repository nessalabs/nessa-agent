#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const AGENT_ACCOUNT_LIST: &str = "agentAccount.list";
    pub const AGENT_ACCOUNT_ADD: &str = "agentAccount.add";
    pub const AGENT_ACCOUNT_RENAME: &str = "agentAccount.rename";
    pub const AGENT_ACCOUNT_SET_DEFAULT: &str = "agentAccount.setDefault";
    pub const AGENT_ACCOUNT_SET_KEY: &str = "agentAccount.setKey";
    pub const AGENT_ACCOUNT_REMOVE: &str = "agentAccount.remove";
    pub const AGENT_ACCOUNT_SIGN_IN_COMMAND: &str = "agentAccount.signInCommand";
    pub const AWAY_KEY_LIST: &str = "awayKey.list";
    pub const AWAY_KEY_SAVE: &str = "awayKey.save";
    pub const AWAY_KEY_FORGET: &str = "awayKey.forget";
    pub const AWAY_KEY_LEND: &str = "awayKey.lend";
    pub const AGENTS_LIST: &str = "agents.list";
    pub const AGENTS_DESCRIBE: &str = "agents.describe";
    pub const AGENTS_APPLY_LAUNCH_SOURCES: &str = "agents.applyLaunchSources";
    pub const AGENTS_SET_LAUNCH_SOURCE: &str = "agents.setLaunchSource";
    pub const AGENTS_SET_NATIVE_HOOKS: &str = "agents.setNativeHooks";
    pub const AGENTS_FOLLOW: &str = "agents.follow";
    pub const AGENTS_RUNTIME_STATUS: &str = "agents.runtimeStatus";
    pub const AGENTS_RECHECK_RUNTIMES: &str = "agents.recheckRuntimes";
    pub const AGENTS_SET_EXECUTABLE_PATH: &str = "agents.setExecutablePath";
    pub const AGENTS_SET_ENABLED: &str = "agents.setEnabled";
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
    pub const DEVICES_LIST: &str = "devices.list";
    pub const PEER_ENROLL: &str = "peer.enroll";
    pub const PEER_LIST: &str = "peer.list";
    pub const PEER_FORGET: &str = "peer.forget";
    pub const PEER_RELAY: &str = "peer.relay";
    pub const PEER_FOLLOW: &str = "peer.follow";
    pub const REMOTE_LIST: &str = "remote.list";
    pub const REMOTE_ADD: &str = "remote.add";
    pub const REMOTE_REMOVE: &str = "remote.remove";
    pub const REMOTE_CREDENTIAL: &str = "remote.credential";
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
    pub const CLOUD_BOXES_REMOVE: &str = "cloud.boxes.remove";
    pub const BUDGET_LIST: &str = "budget.list";
    pub const BUDGET_SET: &str = "budget.set";
    pub const BUDGET_REMOVE: &str = "budget.remove";
    pub const MODEL_USAGE_LIST: &str = "modelUsage.list";
    pub const USAGE_SUMMARY: &str = "usage.summary";
    pub const MODEL_ACCOUNT_GET: &str = "modelAccount.get";
    pub const MODEL_ACCOUNT_SET_KEY: &str = "modelAccount.setKey";
    pub const MODEL_ACCOUNT_CLEAR_KEY: &str = "modelAccount.clearKey";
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
    pub const ALL: &[&str] = &[
        AGENT_ACCOUNT_LIST,
        AGENT_ACCOUNT_ADD,
        AGENT_ACCOUNT_RENAME,
        AGENT_ACCOUNT_SET_DEFAULT,
        AGENT_ACCOUNT_SET_KEY,
        AGENT_ACCOUNT_REMOVE,
        AGENT_ACCOUNT_SIGN_IN_COMMAND,
        AWAY_KEY_LIST,
        AWAY_KEY_SAVE,
        AWAY_KEY_FORGET,
        AWAY_KEY_LEND,
        AGENTS_LIST,
        AGENTS_DESCRIBE,
        AGENTS_APPLY_LAUNCH_SOURCES,
        AGENTS_SET_LAUNCH_SOURCE,
        AGENTS_SET_NATIVE_HOOKS,
        AGENTS_FOLLOW,
        AGENTS_RUNTIME_STATUS,
        AGENTS_RECHECK_RUNTIMES,
        AGENTS_SET_EXECUTABLE_PATH,
        AGENTS_SET_ENABLED,
        PHONE_ENDPOINT,
        PHONE_AUTHORIZE,
        PHONE_STATUS,
        PAIRING_CREATE,
        PAIRING_PENDING,
        PAIRING_STATUS,
        PAIRING_APPROVE,
        PAIRING_DENY,
        PAIRING_CANCEL,
        PAIRING_SET_LINKING,
        PAIRING_SET_TUNNEL,
        PAIRING_TUNNEL,
        DEVICES_LIST,
        PEER_ENROLL,
        PEER_LIST,
        PEER_FORGET,
        PEER_RELAY,
        PEER_FOLLOW,
        REMOTE_LIST,
        REMOTE_ADD,
        REMOTE_REMOVE,
        REMOTE_CREDENTIAL,
        VAULT_STATUS,
        VAULT_SETUP,
        VAULT_UNLOCK,
        VAULT_CHANGE_PASSPHRASE,
        VAULT_MAKE_RECOVERY_CODE,
        VAULT_CONFIRM_RECOVERY_CODE,
        VAULT_UNLOCK_WITH_RECOVERY_CODE,
        VAULT_LOCK,
        BOAT_STATUS,
        BOAT_SAVE,
        BOAT_SIGN_IN,
        BOAT_CANCEL_SIGN_IN,
        BOAT_DISCONNECT,
        AGENT37_STATUS,
        AGENT37_SAVE,
        AGENT37_DISCONNECT,
        CLOUD_READ,
        CLOUD_CHOOSE,
        CLOUD_AWS_PROFILES,
        CLOUD_AWS_BEGIN,
        CLOUD_AWS_READ,
        CLOUD_AWS_PLAN,
        CLOUD_AWS_BACK,
        CLOUD_AWS_APPROVE,
        CLOUD_AWS_REMOVE,
        CLOUD_AWS_AGAIN,
        CLOUD_AWS_CLOSE,
        CLOUD_AWS_GATEWAY,
        CLOUD_BOXES_LIST,
        CLOUD_BOXES_CREATE,
        CLOUD_BOXES_ENSURE,
        CLOUD_BOXES_WAKE,
        CLOUD_BOXES_SLEEP,
        CLOUD_BOXES_RENAME,
        CLOUD_BOXES_DELETE,
        CLOUD_BOXES_REMOVE,
        BUDGET_LIST,
        BUDGET_SET,
        BUDGET_REMOVE,
        MODEL_USAGE_LIST,
        USAGE_SUMMARY,
        MODEL_ACCOUNT_GET,
        MODEL_ACCOUNT_SET_KEY,
        MODEL_ACCOUNT_CLEAR_KEY,
        COMPUTE_ACCOUNTS,
        COMPUTE_CONNECT,
        COMPUTE_DISCONNECT,
        COMPUTE_PRICES,
        COMPUTE_OFFERS,
        COMPUTE_GROUPS,
        COMPUTE_GROUP,
        COMPUTE_START,
        COMPUTE_STOP,
        COMPUTE_ADDRESSES,
        COMPUTE_RUN,
        COMPUTE_START_JOB,
        COMPUTE_READ_JOB,
        COMPUTE_STOP_JOB,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountListError {
    AccountStoreUnavailable,
}
impl ErrorCode for AgentAccountListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountStoreUnavailable => "account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountAddError {
    AccountLimitReached,
    AccountNotFound,
    AccountStoreUnavailable,
    AgentUnavailable,
    LabelTaken,
}
impl ErrorCode for AgentAccountAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountLimitReached => "account_limit_reached",
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
            Self::AgentUnavailable => "agent_unavailable",
            Self::LabelTaken => "label_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountRenameError {
    AccountNotFound,
    AccountStoreUnavailable,
    LabelTaken,
}
impl ErrorCode for AgentAccountRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
            Self::LabelTaken => "label_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountSetDefaultError {
    AccountNotActive,
    AccountNotFound,
    AccountStoreUnavailable,
}
impl ErrorCode for AgentAccountSetDefaultError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountSetKeyError {
    AccountNotActive,
    AccountNotFound,
    AccountStoreUnavailable,
    AgentUnavailable,
}
impl ErrorCode for AgentAccountSetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
            Self::AgentUnavailable => "agent_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountRemoveError {
    AccountNotFound,
    AccountStoreUnavailable,
}
impl ErrorCode for AgentAccountRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountSignInCommandError {
    AccountNotActive,
    AccountNotFound,
    AccountStoreUnavailable,
    AgentNotInstalled,
    AgentSignsInWithItsProvider,
    AgentUnavailable,
}
impl ErrorCode for AgentAccountSignInCommandError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
            Self::AccountStoreUnavailable => "account_store_unavailable",
            Self::AgentNotInstalled => "agent_not_installed",
            Self::AgentSignsInWithItsProvider => "agent_signs_in_with_its_provider",
            Self::AgentUnavailable => "agent_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeyListError {
    AwayKeyStorageUnavailable,
    VaultLocked,
}
impl ErrorCode for AwayKeyListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwayKeyStorageUnavailable => "away_key_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeySaveError {
    AwayKeyAuditUnavailable,
    AwayKeyNotTaken,
    AwayKeyStorageUnavailable,
    VaultLocked,
}
impl ErrorCode for AwayKeySaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwayKeyAuditUnavailable => "away_key_audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::AwayKeyStorageUnavailable => "away_key_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeyForgetError {
    AwayKeyAuditUnavailable,
    AwayKeyNotTaken,
    AwayKeyStorageUnavailable,
    VaultLocked,
}
impl ErrorCode for AwayKeyForgetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwayKeyAuditUnavailable => "away_key_audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::AwayKeyStorageUnavailable => "away_key_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeyLendError {
    AwayKeyAuditUnavailable,
    AwayKeyNotTaken,
}
impl ErrorCode for AwayKeyLendError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwayKeyAuditUnavailable => "away_key_audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsListError {
    ConversationsNotConfigured,
}
impl ErrorCode for AgentsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsDescribeError {}
impl ErrorCode for AgentsDescribeError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsApplyLaunchSourcesError {
    AgentRuntimeAuditFailed,
    ConversationsNotConfigured,
    GatewayCannotRestart,
}
impl ErrorCode for AgentsApplyLaunchSourcesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::GatewayCannotRestart => "gateway_cannot_restart",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsSetLaunchSourceError {
    AgentRuntimeAuditFailed,
    AgentRuntimeStorageFailed,
    ConversationsNotConfigured,
}
impl ErrorCode for AgentsSetLaunchSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsSetNativeHooksError {
    AgentRuntimeAuditFailed,
    AgentRuntimeStorageFailed,
    ConversationsNotConfigured,
}
impl ErrorCode for AgentsSetNativeHooksError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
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
pub enum AgentsRuntimeStatusError {}
impl ErrorCode for AgentsRuntimeStatusError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsRecheckRuntimesError {
    AgentRuntimeManaged,
    RateLimited(shapes::AgentRuntimeRateLimitedDetails),
}
impl ErrorCode for AgentsRecheckRuntimesError {
    fn code(&self) -> &'static str {
        match self {
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::RateLimited(_) => "rate_limited",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::RateLimited(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsSetExecutablePathError {
    AgentExecutableInvalid(shapes::AgentExecutableInvalidDetails),
    AgentRuntimeAuditFailed,
    AgentRuntimeManaged,
    AgentRuntimeStorageFailed,
    ConversationsNotConfigured,
}
impl ErrorCode for AgentsSetExecutablePathError {
    fn code(&self) -> &'static str {
        match self {
            Self::AgentExecutableInvalid(_) => "agent_executable_invalid",
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExecutableInvalid(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsSetEnabledError {
    AgentRuntimeAuditFailed,
    AgentRuntimeStorageFailed,
    ConversationsNotConfigured,
    LaunchChanged,
    NotACatalogAgent,
}
impl ErrorCode for AgentsSetEnabledError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::LaunchChanged => "launch_changed",
            Self::NotACatalogAgent => "not_a_catalog_agent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneEndpointError {
    PairingNotConfigured,
    PairingUnavailable,
}
impl ErrorCode for PhoneEndpointError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneAuthorizeError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
    PairingCapacity,
    PairingSlotOccupied,
}
impl ErrorCode for PhoneAuthorizeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingCapacity => "pairing_capacity",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneStatusError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PhoneStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingCreateError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
    PairingCapacity,
    PairingSlotOccupied,
}
impl ErrorCode for PairingCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingCapacity => "pairing_capacity",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingPendingError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingPendingError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingStatusError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingApproveError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingDenyError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingDenyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingCancelError {
    PairingNotConfigured,
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingCancelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingSetLinkingError {
    PairingBusy,
    PairingAddressInUse,
    PairingUnavailable,
    PairingAuditUnavailable,
}
impl ErrorCode for PairingSetLinkingError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingBusy => "pairing_busy",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingAuditUnavailable => "pairing_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingSetTunnelError {
    PairingBusy,
    PairingAddressInUse,
    PairingUnavailable,
    PairingAuditUnavailable,
    PairingLinkingOff,
    PairingTunnelIncomplete,
}
impl ErrorCode for PairingSetTunnelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingBusy => "pairing_busy",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingAuditUnavailable => "pairing_audit_unavailable",
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::PairingTunnelIncomplete => "pairing_tunnel_incomplete",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingTunnelError {
    PairingBusy,
    PairingUnavailable,
}
impl ErrorCode for PairingTunnelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevicesListError {}
impl ErrorCode for DevicesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerEnrollError {
    PeerNotConfigured,
    PeerBusy,
    PeerUnreachable,
    PeerInvitationRefused,
    PeerWrongInvitation,
    PeerOwnGateway,
    PeerExists,
    PeerCapacity,
    PeerUnavailable,
    PeerAuditUnavailable,
}
impl ErrorCode for PeerEnrollError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerBusy => "peer_busy",
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::PeerExists => "peer_exists",
            Self::PeerCapacity => "peer_capacity",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerListError {
    PeerNotConfigured,
    PeerUnavailable,
}
impl ErrorCode for PeerListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerUnavailable => "peer_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerForgetError {
    PeerNotConfigured,
    PeerBusy,
    PeerNotFound,
    PeerUnavailable,
    PeerAuditUnavailable,
}
impl ErrorCode for PeerForgetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerBusy => "peer_busy",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerRelayError {
    PeerNotConfigured,
    PeerBusy,
    PeerNotFound,
    PeerUnavailable,
    PeerAuditUnavailable,
}
impl ErrorCode for PeerRelayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerBusy => "peer_busy",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerFollowError {
    PeerNotConfigured,
    PeerBusy,
    PeerNotFound,
    PeerUnavailable,
    PeerAuditUnavailable,
}
impl ErrorCode for PeerFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerBusy => "peer_busy",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteListError {
    VaultLocked,
}
impl ErrorCode for RemoteListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteAddError {
    VaultLocked,
    WrongGateway,
    RemoteAlreadyAdded,
    RemoteLimit,
    RemoteNoPort,
    AuditUnavailable,
}
impl ErrorCode for RemoteAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::WrongGateway => "wrongGateway",
            Self::RemoteAlreadyAdded => "remote_already_added",
            Self::RemoteLimit => "remote_limit",
            Self::RemoteNoPort => "remote_no_port",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteRemoveError {
    VaultLocked,
    RemoteNotFound,
    AuditUnavailable,
}
impl ErrorCode for RemoteRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::RemoteNotFound => "remote_not_found",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteCredentialError {
    VaultLocked,
    RemoteNotFound,
}
impl ErrorCode for RemoteCredentialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::RemoteNotFound => "remote_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultStatusError {
    VaultUnavailable,
}
impl ErrorCode for VaultStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultSetupError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultPassphrasePolicy,
    VaultBusy,
    VaultAlreadyConfigured,
    VaultCapacity,
    VaultMigrationUnavailable,
    VaultDeviceKeyUnavailable,
    VaultRecoveryCodeNeeded,
}
impl ErrorCode for VaultSetupError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultBusy => "vault_busy",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultCapacity => "vault_capacity",
            Self::VaultMigrationUnavailable => "vault_migration_unavailable",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultUnlockError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultPassphrasePolicy,
    VaultWrongPassphrase,
    VaultBusy,
    VaultCooldown,
    VaultMigrationUnavailable,
    VaultDeviceKeyMissing,
    VaultDeviceKeyUnavailable,
}
impl ErrorCode for VaultUnlockError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::VaultBusy => "vault_busy",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultMigrationUnavailable => "vault_migration_unavailable",
            Self::VaultDeviceKeyMissing => "vault_device_key_missing",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultChangePassphraseError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultPassphrasePolicy,
    VaultBusy,
    VaultDeviceKeyUnavailable,
    VaultRecoveryCodeNeeded,
    VaultChangeUnchanged,
    VaultChangeUnchangedAuditUnavailable,
    VaultChangeNotConfirmed,
    VaultChangeNotConfirmedAuditUnavailable,
    VaultChangedAuditUnavailable,
}
impl ErrorCode for VaultChangePassphraseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultBusy => "vault_busy",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultChangeUnchanged => "vault_change_unchanged",
            Self::VaultChangeUnchangedAuditUnavailable => {
                "vault_change_unchanged_audit_unavailable"
            }
            Self::VaultChangeNotConfirmed => "vault_change_not_confirmed",
            Self::VaultChangeNotConfirmedAuditUnavailable => {
                "vault_change_not_confirmed_audit_unavailable"
            }
            Self::VaultChangedAuditUnavailable => "vault_changed_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultMakeRecoveryCodeError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultPasswordChangeNeeded,
}
impl ErrorCode for VaultMakeRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultConfirmRecoveryCodeError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultBusy,
    VaultCapacity,
    VaultRecoveryCodeNeeded,
    VaultRecoveryCodeInvalid,
    VaultWrongRecoveryCode,
    VaultRecoveryCodeNotConfirmed,
    VaultPasswordChangeNeeded,
}
impl ErrorCode for VaultConfirmRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultBusy => "vault_busy",
            Self::VaultCapacity => "vault_capacity",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
            Self::VaultRecoveryCodeNotConfirmed => "vault_recovery_code_not_confirmed",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultUnlockWithRecoveryCodeError {
    VaultUnavailable,
    VaultLocked,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
    VaultBusy,
    VaultRecoveryCodeInvalid,
    VaultWrongRecoveryCode,
}
impl ErrorCode for VaultUnlockWithRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultBusy => "vault_busy",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLockError {
    VaultUnavailable,
    VaultSessionClosed,
    VaultSessionOwned,
    VaultAuditUnavailable,
}
impl ErrorCode for VaultLockError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatStatusError {
    BoatStorageUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatSaveError {
    VaultLocked,
    BoatWorkerUnavailable,
    BoatEnvironmentBlocksCredentials,
    BoatResourceMissing,
    BoatStorageUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatSaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatWorkerUnavailable => "boat_worker_unavailable",
            Self::BoatEnvironmentBlocksCredentials => "boat_environment_blocks_credentials",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatSignInError {
    VaultLocked,
    BoatSignInUnavailable,
    BoatStorageUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatSignInUnavailable => "boat_sign_in_unavailable",
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatCancelSignInError {
    BoatStorageUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatCancelSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatDisconnectError {
    VaultLocked,
    BoatStorageUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37StatusError {
    Agent37StorageUnavailable,
    Agent37Unavailable,
}
impl ErrorCode for Agent37StatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::Agent37StorageUnavailable => "agent37_storage_unavailable",
            Self::Agent37Unavailable => "agent37_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37SaveError {
    VaultLocked,
    Agent37NotConfigured,
    Agent37Unavailable,
    Agent37ResourceMissing,
    Agent37StorageUnavailable,
    Agent37Unreachable,
}
impl ErrorCode for Agent37SaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConfigured => "agent37_not_configured",
            Self::Agent37Unavailable => "agent37_unavailable",
            Self::Agent37ResourceMissing => "agent37_resource_missing",
            Self::Agent37StorageUnavailable => "agent37_storage_unavailable",
            Self::Agent37Unreachable => "agent37_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37DisconnectError {
    VaultLocked,
    Agent37NotConfigured,
    Agent37StorageUnavailable,
}
impl ErrorCode for Agent37DisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConfigured => "agent37_not_configured",
            Self::Agent37StorageUnavailable => "agent37_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudReadError {
    CloudStorageUnavailable,
}
impl ErrorCode for CloudReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudStorageUnavailable => "cloud_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudChooseError {
    VaultLocked,
    CloudNotConfigured,
    CloudStorageUnavailable,
}
impl ErrorCode for CloudChooseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudStorageUnavailable => "cloud_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsProfilesError {
    AwsSetupUnavailable,
}
impl ErrorCode for CloudAwsProfilesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsBeginError {
    AwsSetupUnavailable,
    AwsProfileUnknown,
    AwsRegionNeeded,
    AwsDenied,
    AwsUnavailable,
    AwsStackStuck,
    AwsAuditUnavailable,
}
impl ErrorCode for CloudAwsBeginError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AwsAuditUnavailable => "aws_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsReadError {
    AwsSetupUnavailable,
}
impl ErrorCode for CloudAwsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsPlanError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for CloudAwsPlanError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsBackError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for CloudAwsBackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsApproveError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for CloudAwsApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsRemoveError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for CloudAwsRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsAgainError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for CloudAwsAgainError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsCloseError {
    AwsSetupUnavailable,
    AwsAuditUnavailable,
}
impl ErrorCode for CloudAwsCloseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsAuditUnavailable => "aws_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAwsGatewayError {
    AwsSetupUnavailable,
    AwsSetupNotOpen,
    AwsSetupMovedOn,
    AwsDenied,
    AwsUnavailable,
    AwsStackStuck,
}
impl ErrorCode for CloudAwsGatewayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesListError {
    CloudBoxStorageUnavailable,
}
impl ErrorCode for CloudBoxesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesCreateError {
    VaultLocked,
    CloudNotConfigured,
    CloudBoxOnAnotherAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxSeveralMachines,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
    CloudBoxNotActive,
    CloudBoxBeingRemoved,
    CloudBoxStopping,
    CloudBoxNotRunning,
    CloudBoxMachineGone,
    CloudBoxAnotherMachine,
    CloudBoxLostItsLabel,
    CloudBoxStillBeingSetUp,
    CloudBoxAdmissionRefused,
    CloudBoxBootstrapFailed,
    CloudBoxNotFound,
    CloudBoxAlreadyExists,
    CloudBoxImageMissing,
}
impl ErrorCode for CloudBoxesCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxNotRunning => "cloud_box_not_running",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
            Self::CloudBoxAnotherMachine => "cloud_box_another_machine",
            Self::CloudBoxLostItsLabel => "cloud_box_lost_its_label",
            Self::CloudBoxStillBeingSetUp => "cloud_box_still_being_set_up",
            Self::CloudBoxAdmissionRefused => "cloud_box_admission_refused",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxAlreadyExists => "cloud_box_already_exists",
            Self::CloudBoxImageMissing => "cloud_box_image_missing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesEnsureError {
    VaultLocked,
    CloudNotConfigured,
    CloudBoxOnAnotherAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxSeveralMachines,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
    CloudBoxNotActive,
    CloudBoxBeingRemoved,
    CloudBoxStopping,
    CloudBoxNotRunning,
    CloudBoxMachineGone,
    CloudBoxAnotherMachine,
    CloudBoxLostItsLabel,
    CloudBoxStillBeingSetUp,
    CloudBoxAdmissionRefused,
    CloudBoxBootstrapFailed,
    CloudBoxImageMissing,
}
impl ErrorCode for CloudBoxesEnsureError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxNotRunning => "cloud_box_not_running",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
            Self::CloudBoxAnotherMachine => "cloud_box_another_machine",
            Self::CloudBoxLostItsLabel => "cloud_box_lost_its_label",
            Self::CloudBoxStillBeingSetUp => "cloud_box_still_being_set_up",
            Self::CloudBoxAdmissionRefused => "cloud_box_admission_refused",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
            Self::CloudBoxImageMissing => "cloud_box_image_missing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesWakeError {
    VaultLocked,
    CloudNotConfigured,
    CloudBoxOnAnotherAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxSeveralMachines,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
    CloudBoxNotActive,
    CloudBoxBeingRemoved,
    CloudBoxStopping,
    CloudBoxNotRunning,
    CloudBoxMachineGone,
    CloudBoxAnotherMachine,
    CloudBoxLostItsLabel,
    CloudBoxStillBeingSetUp,
    CloudBoxAdmissionRefused,
    CloudBoxBootstrapFailed,
    CloudBoxNotFound,
}
impl ErrorCode for CloudBoxesWakeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxNotRunning => "cloud_box_not_running",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
            Self::CloudBoxAnotherMachine => "cloud_box_another_machine",
            Self::CloudBoxLostItsLabel => "cloud_box_lost_its_label",
            Self::CloudBoxStillBeingSetUp => "cloud_box_still_being_set_up",
            Self::CloudBoxAdmissionRefused => "cloud_box_admission_refused",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
            Self::CloudBoxNotFound => "cloud_box_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesSleepError {
    VaultLocked,
    CloudNotConfigured,
    CloudBoxOnAnotherAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxSeveralMachines,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
    CloudBoxNotFound,
    CloudBoxNotActive,
    CloudBoxActiveWork,
    CloudBoxStopping,
    CloudBoxStillRunning,
    CloudBoxBeingRemoved,
    CloudBoxNotRunning,
    CloudBoxMachineGone,
    CloudBoxBootstrapFailed,
}
impl ErrorCode for CloudBoxesSleepError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxActiveWork => "cloud_box_active_work",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxStillRunning => "cloud_box_still_running",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxNotRunning => "cloud_box_not_running",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesRenameError {
    CloudBoxNotFound,
    CloudBoxBeingRemoved,
    CloudBoxStorageUnavailable,
}
impl ErrorCode for CloudBoxesRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesDeleteError {
    VaultLocked,
    CloudNotConfigured,
    CloudBoxOnAnotherAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxSeveralMachines,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
    CloudBoxNotFound,
    CloudBoxNotActive,
    CloudBoxInUse,
    CloudBoxBeingRemoved,
    CloudBoxMachineGone,
}
impl ErrorCode for CloudBoxesDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxInUse => "cloud_box_in_use",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxesRemoveError {
    VaultLocked,
    CloudBoxNotFound,
    CloudBoxNotActive,
    CloudBoxInUse,
    CloudBoxOnThisAccount,
    CloudBoxNotOffered,
    CloudBoxHeld,
    CloudBoxSignInRefused,
    CloudBoxNoFunds,
    CloudBoxAccountNotReady,
    CloudBoxNoClearAnswer,
    CloudBoxStorageUnavailable,
}
impl ErrorCode for CloudBoxesRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxInUse => "cloud_box_in_use",
            Self::CloudBoxOnThisAccount => "cloud_box_on_this_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetListError {
    BudgetStoreUnavailable,
}
impl ErrorCode for BudgetListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetSetError {
    BudgetSubjectNotFound,
    BudgetCapacity,
    BudgetStoreUnavailable,
}
impl ErrorCode for BudgetSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetCapacity => "budget_capacity",
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetRemoveError {
    BudgetStoreUnavailable,
}
impl ErrorCode for BudgetRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelUsageListError {
    BudgetSubjectNotFound,
    BudgetStoreUnavailable,
}
impl ErrorCode for ModelUsageListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageSummaryError {
    UsageWindowTooLong,
    BudgetSubjectNotFound,
    BudgetStoreUnavailable,
}
impl ErrorCode for UsageSummaryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::UsageWindowTooLong => "usage_window_too_long",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelAccountGetError {
    GroupNotFound,
    ModelAccountStoreUnavailable,
}
impl ErrorCode for ModelAccountGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::ModelAccountStoreUnavailable => "model_account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelAccountSetKeyError {
    GroupNotFound,
    ModelKeyRejected,
    ModelProviderUnanswered,
    ModelAccountStoreUnavailable,
}
impl ErrorCode for ModelAccountSetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
            Self::ModelAccountStoreUnavailable => "model_account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelAccountClearKeyError {
    ModelAccountStoreUnavailable,
}
impl ErrorCode for ModelAccountClearKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ModelAccountStoreUnavailable => "model_account_store_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeAccountsError {
    ComputeStorageUnavailable,
    VaultLocked,
}
impl ErrorCode for ComputeAccountsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeConnectError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeAlreadyConnected,
    ComputeInUse,
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeConnectError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeAlreadyConnected => "compute_already_connected",
            Self::ComputeInUse => "compute_in_use",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeDisconnectError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeInUse,
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeDisconnectError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeInUse => "compute_in_use",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputePricesError {
    ComputeNotConfigured,
}
impl ErrorCode for ComputePricesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ComputeNotConfigured => "compute_not_configured",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeOffersError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    VaultLocked,
}
impl ErrorCode for ComputeOffersError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeGroupsError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    VaultLocked,
}
impl ErrorCode for ComputeGroupsError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeGroupError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    VaultLocked,
}
impl ErrorCode for ComputeGroupError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeStartError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeGroupDiffers,
    ComputeKeyRefused,
    ComputeLeftRunning(shapes::ComputeReasonDetails),
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeOutOfBounds,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeShapeNotOffered,
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeStartError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeGroupDiffers => "compute_group_differs",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeLeftRunning(_) => "compute_left_running",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeShapeNotOffered => "compute_shape_not_offered",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeLeftRunning(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeStopError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeStopError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeAddressesError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    VaultLocked,
}
impl ErrorCode for ComputeAddressesError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeRunError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeOutOfBounds,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeRunError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeStartJobError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeJobDiffers,
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeOutOfBounds,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeStartJobError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeJobDiffers => "compute_job_differs",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeReadJobError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeOutOfBounds,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    VaultLocked,
}
impl ErrorCode for ComputeReadJobError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeStopJobError {
    ComputeAccountRefused(shapes::ComputeReasonDetails),
    ComputeKeyRefused,
    ComputeNoRoom,
    ComputeNotConfigured,
    ComputeNotConnected,
    ComputeNotFound,
    ComputeOutOfBounds,
    ComputeQuota,
    ComputeRejected(shapes::ComputeReasonDetails),
    ComputeStorageUnavailable,
    ComputeUnavailable(shapes::ComputeReasonDetails),
    ComputeUncertain(shapes::ComputeReasonDetails),
    ComputeUnrecorded,
    VaultLocked,
}
impl ErrorCode for ComputeStopJobError {
    fn code(&self) -> &'static str {
        match self {
            Self::ComputeAccountRefused(_) => "compute_account_refused",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeRejected(_) => "compute_rejected",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::ComputeUnavailable(_) => "compute_unavailable",
            Self::ComputeUncertain(_) => "compute_uncertain",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::VaultLocked => "vault_locked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::ComputeAccountRefused(details) => Some(json!(details)),
            Self::ComputeRejected(details) => Some(json!(details)),
            Self::ComputeUnavailable(details) => Some(json!(details)),
            Self::ComputeUncertain(details) => Some(json!(details)),
            _ => None,
        }
    }
}
pub struct AgentAccountList;
impl Method for AgentAccountList {
    const NAME: &'static str = names::AGENT_ACCOUNT_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentAccountListResult;
    type Error = AgentAccountListError;
}
pub struct AgentAccountAdd;
impl Method for AgentAccountAdd {
    const NAME: &'static str = names::AGENT_ACCOUNT_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountAddParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountAddError;
}
pub struct AgentAccountRename;
impl Method for AgentAccountRename {
    const NAME: &'static str = names::AGENT_ACCOUNT_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountRenameParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountRenameError;
}
pub struct AgentAccountSetDefault;
impl Method for AgentAccountSetDefault {
    const NAME: &'static str = names::AGENT_ACCOUNT_SET_DEFAULT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountSetDefaultParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AgentAccountSetDefaultError;
}
pub struct AgentAccountSetKey;
impl Method for AgentAccountSetKey {
    const NAME: &'static str = names::AGENT_ACCOUNT_SET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountSetKeyParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountSetKeyError;
}
pub struct AgentAccountRemove;
impl Method for AgentAccountRemove {
    const NAME: &'static str = names::AGENT_ACCOUNT_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountRemoveParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountRemoveError;
}
pub struct AgentAccountSignInCommand;
impl Method for AgentAccountSignInCommand {
    const NAME: &'static str = names::AGENT_ACCOUNT_SIGN_IN_COMMAND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountSignInCommandParams;
    type Answer = shapes::AgentAccountSignInCommandResult;
    type Error = AgentAccountSignInCommandError;
}
pub struct AwayKeyList;
impl Method for AwayKeyList {
    const NAME: &'static str = names::AWAY_KEY_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeyListError;
}
pub struct AwayKeySave;
impl Method for AwayKeySave {
    const NAME: &'static str = names::AWAY_KEY_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeySaveParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeySaveError;
}
pub struct AwayKeyForget;
impl Method for AwayKeyForget {
    const NAME: &'static str = names::AWAY_KEY_FORGET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeyForgetParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeyForgetError;
}
pub struct AwayKeyLend;
impl Method for AwayKeyLend {
    const NAME: &'static str = names::AWAY_KEY_LEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeyLendParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AwayKeyLendError;
}
pub struct AgentsList;
impl Method for AgentsList {
    const NAME: &'static str = names::AGENTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentsListResult;
    type Error = AgentsListError;
}
pub struct AgentsDescribe;
impl Method for AgentsDescribe {
    const NAME: &'static str = names::AGENTS_DESCRIBE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentsDescribeResult;
    type Error = AgentsDescribeError;
}
pub struct AgentsApplyLaunchSources;
impl Method for AgentsApplyLaunchSources {
    const NAME: &'static str = names::AGENTS_APPLY_LAUNCH_SOURCES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsApplyLaunchSourcesParams;
    type Answer = shapes::AgentsApplyLaunchSourcesResult;
    type Error = AgentsApplyLaunchSourcesError;
}
pub struct AgentsSetLaunchSource;
impl Method for AgentsSetLaunchSource {
    const NAME: &'static str = names::AGENTS_SET_LAUNCH_SOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsSetLaunchSourceParams;
    type Answer = shapes::AgentsSetLaunchSourceResult;
    type Error = AgentsSetLaunchSourceError;
}
pub struct AgentsSetNativeHooks;
impl Method for AgentsSetNativeHooks {
    const NAME: &'static str = names::AGENTS_SET_NATIVE_HOOKS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsSetNativeHooksParams;
    type Answer = shapes::AgentsSetNativeHooksResult;
    type Error = AgentsSetNativeHooksError;
}
pub struct AgentsFollow;
impl Method for AgentsFollow {
    const NAME: &'static str = names::AGENTS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AgentsFollowError;
}
pub struct AgentsRuntimeStatus;
impl Method for AgentsRuntimeStatus {
    const NAME: &'static str = names::AGENTS_RUNTIME_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentsRuntimeStatusResult;
    type Error = AgentsRuntimeStatusError;
}
pub struct AgentsRecheckRuntimes;
impl Method for AgentsRecheckRuntimes {
    const NAME: &'static str = names::AGENTS_RECHECK_RUNTIMES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsRecheckRuntimesParams;
    type Answer = shapes::AgentsRecheckRuntimesResult;
    type Error = AgentsRecheckRuntimesError;
}
pub struct AgentsSetExecutablePath;
impl Method for AgentsSetExecutablePath {
    const NAME: &'static str = names::AGENTS_SET_EXECUTABLE_PATH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsSetExecutablePathParams;
    type Answer = shapes::AgentsSetExecutablePathResult;
    type Error = AgentsSetExecutablePathError;
}
pub struct AgentsSetEnabled;
impl Method for AgentsSetEnabled {
    const NAME: &'static str = names::AGENTS_SET_ENABLED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsSetEnabledParams;
    type Answer = shapes::AgentsSetEnabledResult;
    type Error = AgentsSetEnabledError;
}
pub struct PhoneEndpoint;
impl Method for PhoneEndpoint {
    const NAME: &'static str = names::PHONE_ENDPOINT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhoneEndpointParams;
    type Answer = shapes::PhoneDiscovery;
    type Error = PhoneEndpointError;
}
pub struct PhoneAuthorize;
impl Method for PhoneAuthorize {
    const NAME: &'static str = names::PHONE_AUTHORIZE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhoneAuthorizeParams;
    type Answer = shapes::PhoneAuthorizationStatus;
    type Error = PhoneAuthorizeError;
}
pub struct PhoneStatus;
impl Method for PhoneStatus {
    const NAME: &'static str = names::PHONE_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhoneStatusParams;
    type Answer = shapes::PhoneAuthorizationStatus;
    type Error = PhoneStatusError;
}
pub struct PairingCreate;
impl Method for PairingCreate {
    const NAME: &'static str = names::PAIRING_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingCreateParams;
    type Answer = shapes::PairingCreateResult;
    type Error = PairingCreateError;
}
pub struct PairingPending;
impl Method for PairingPending {
    const NAME: &'static str = names::PAIRING_PENDING;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PairingPendingResult;
    type Error = PairingPendingError;
}
pub struct PairingStatus;
impl Method for PairingStatus {
    const NAME: &'static str = names::PAIRING_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingStatusError;
}
pub struct PairingApprove;
impl Method for PairingApprove {
    const NAME: &'static str = names::PAIRING_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingApproveParams;
    type Answer = shapes::PairingApproveResult;
    type Error = PairingApproveError;
}
pub struct PairingDeny;
impl Method for PairingDeny {
    const NAME: &'static str = names::PAIRING_DENY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingDenyError;
}
pub struct PairingCancel;
impl Method for PairingCancel {
    const NAME: &'static str = names::PAIRING_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingCancelError;
}
pub struct PairingSetLinking;
impl Method for PairingSetLinking {
    const NAME: &'static str = names::PAIRING_SET_LINKING;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingSetLinkingParams;
    type Answer = shapes::PairingSetLinkingResult;
    type Error = PairingSetLinkingError;
}
pub struct PairingSetTunnel;
impl Method for PairingSetTunnel {
    const NAME: &'static str = names::PAIRING_SET_TUNNEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingSetTunnelParams;
    type Answer = shapes::PairingSetTunnelResult;
    type Error = PairingSetTunnelError;
}
pub struct PairingTunnel;
impl Method for PairingTunnel {
    const NAME: &'static str = names::PAIRING_TUNNEL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PairingTunnelResult;
    type Error = PairingTunnelError;
}
pub struct DevicesList;
impl Method for DevicesList {
    const NAME: &'static str = names::DEVICES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::DevicesListResult;
    type Error = DevicesListError;
}
pub struct PeerEnroll;
impl Method for PeerEnroll {
    const NAME: &'static str = names::PEER_ENROLL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::PeerEnrollParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerEnrollError;
}
pub struct PeerList;
impl Method for PeerList {
    const NAME: &'static str = names::PEER_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PeerListResult;
    type Error = PeerListError;
}
pub struct PeerForget;
impl Method for PeerForget {
    const NAME: &'static str = names::PEER_FORGET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerForgetParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerForgetError;
}
pub struct PeerRelay;
impl Method for PeerRelay {
    const NAME: &'static str = names::PEER_RELAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerRelayParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerRelayError;
}
pub struct PeerFollow;
impl Method for PeerFollow {
    const NAME: &'static str = names::PEER_FOLLOW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerFollowParams;
    type Answer = shapes::PeerFollowResult;
    type Error = PeerFollowError;
}
pub struct RemoteList;
impl Method for RemoteList {
    const NAME: &'static str = names::REMOTE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::RemoteListResult;
    type Error = RemoteListError;
}
pub struct RemoteAdd;
impl Method for RemoteAdd {
    const NAME: &'static str = names::REMOTE_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteAddParams;
    type Answer = shapes::RemoteGateway;
    type Error = RemoteAddError;
}
pub struct RemoteRemove;
impl Method for RemoteRemove {
    const NAME: &'static str = names::REMOTE_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteIdParams;
    type Answer = shapes::RemoteGateway;
    type Error = RemoteRemoveError;
}
pub struct RemoteCredential;
impl Method for RemoteCredential {
    const NAME: &'static str = names::REMOTE_CREDENTIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteIdParams;
    type Answer = shapes::RemoteCredentialResult;
    type Error = RemoteCredentialError;
}
pub struct VaultStatus;
impl Method for VaultStatus {
    const NAME: &'static str = names::VAULT_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultStatusError;
}
pub struct VaultSetup;
impl Method for VaultSetup {
    const NAME: &'static str = names::VAULT_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultSetupError;
}
pub struct VaultUnlock;
impl Method for VaultUnlock {
    const NAME: &'static str = names::VAULT_UNLOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultUnlockError;
}
pub struct VaultChangePassphrase;
impl Method for VaultChangePassphrase {
    const NAME: &'static str = names::VAULT_CHANGE_PASSPHRASE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultPassphraseChangeStatus;
    type Error = VaultChangePassphraseError;
}
pub struct VaultMakeRecoveryCode;
impl Method for VaultMakeRecoveryCode {
    const NAME: &'static str = names::VAULT_MAKE_RECOVERY_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VaultRecoveryCode;
    type Error = VaultMakeRecoveryCodeError;
}
pub struct VaultConfirmRecoveryCode;
impl Method for VaultConfirmRecoveryCode {
    const NAME: &'static str = names::VAULT_CONFIRM_RECOVERY_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VaultRecoveryCodeParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultConfirmRecoveryCodeError;
}
pub struct VaultUnlockWithRecoveryCode;
impl Method for VaultUnlockWithRecoveryCode {
    const NAME: &'static str = names::VAULT_UNLOCK_WITH_RECOVERY_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultRecoveryCodeParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultUnlockWithRecoveryCodeError;
}
pub struct VaultLock;
impl Method for VaultLock {
    const NAME: &'static str = names::VAULT_LOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultLockError;
}
pub struct BoatStatus;
impl Method for BoatStatus {
    const NAME: &'static str = names::BOAT_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatStatusError;
}
pub struct BoatSave;
impl Method for BoatSave {
    const NAME: &'static str = names::BOAT_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::BoatSaveParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatSaveError;
}
pub struct BoatSignIn;
impl Method for BoatSignIn {
    const NAME: &'static str = names::BOAT_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatSignInError;
}
pub struct BoatCancelSignIn;
impl Method for BoatCancelSignIn {
    const NAME: &'static str = names::BOAT_CANCEL_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatCancelSignInError;
}
pub struct BoatDisconnect;
impl Method for BoatDisconnect {
    const NAME: &'static str = names::BOAT_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatDisconnectError;
}
pub struct Agent37Status;
impl Method for Agent37Status {
    const NAME: &'static str = names::AGENT37_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::Agent37Status;
    type Error = Agent37StatusError;
}
pub struct Agent37Save;
impl Method for Agent37Save {
    const NAME: &'static str = names::AGENT37_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::Agent37SaveParams;
    type Answer = shapes::Agent37Status;
    type Error = Agent37SaveError;
}
pub struct Agent37Disconnect;
impl Method for Agent37Disconnect {
    const NAME: &'static str = names::AGENT37_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::Agent37Status;
    type Error = Agent37DisconnectError;
}
pub struct CloudRead;
impl Method for CloudRead {
    const NAME: &'static str = names::CLOUD_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudChoice;
    type Error = CloudReadError;
}
pub struct CloudChoose;
impl Method for CloudChoose {
    const NAME: &'static str = names::CLOUD_CHOOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudChooseParams;
    type Answer = shapes::CloudChoice;
    type Error = CloudChooseError;
}
pub struct CloudAwsProfiles;
impl Method for CloudAwsProfiles {
    const NAME: &'static str = names::CLOUD_AWS_PROFILES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwsProfilesResult;
    type Error = CloudAwsProfilesError;
}
pub struct CloudAwsBegin;
impl Method for CloudAwsBegin {
    const NAME: &'static str = names::CLOUD_AWS_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::AwsSetupBeginParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsBeginError;
}
pub struct CloudAwsRead;
impl Method for CloudAwsRead {
    const NAME: &'static str = names::CLOUD_AWS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwsSetupReadResult;
    type Error = CloudAwsReadError;
}
pub struct CloudAwsPlan;
impl Method for CloudAwsPlan {
    const NAME: &'static str = names::CLOUD_AWS_PLAN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPlanParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsPlanError;
}
pub struct CloudAwsBack;
impl Method for CloudAwsBack {
    const NAME: &'static str = names::CLOUD_AWS_BACK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsBackError;
}
pub struct CloudAwsApprove;
impl Method for CloudAwsApprove {
    const NAME: &'static str = names::CLOUD_AWS_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsApproveError;
}
pub struct CloudAwsRemove;
impl Method for CloudAwsRemove {
    const NAME: &'static str = names::CLOUD_AWS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsRemoveError;
}
pub struct CloudAwsAgain;
impl Method for CloudAwsAgain {
    const NAME: &'static str = names::CLOUD_AWS_AGAIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = CloudAwsAgainError;
}
pub struct CloudAwsClose;
impl Method for CloudAwsClose {
    const NAME: &'static str = names::CLOUD_AWS_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = CloudAwsCloseError;
}
pub struct CloudAwsGateway;
impl Method for CloudAwsGateway {
    const NAME: &'static str = names::CLOUD_AWS_GATEWAY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::AwsSetupGatewayParams;
    type Answer = shapes::AwsSetupGatewayResult;
    type Error = CloudAwsGatewayError;
}
pub struct CloudBoxesList;
impl Method for CloudBoxesList {
    const NAME: &'static str = names::CLOUD_BOXES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudBoxesListResult;
    type Error = CloudBoxesListError;
}
pub struct CloudBoxesCreate;
impl Method for CloudBoxesCreate {
    const NAME: &'static str = names::CLOUD_BOXES_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::CloudBoxCreateParams;
    type Answer = shapes::CloudBoxCreateResult;
    type Error = CloudBoxesCreateError;
}
pub struct CloudBoxesEnsure;
impl Method for CloudBoxesEnsure {
    const NAME: &'static str = names::CLOUD_BOXES_ENSURE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::CloudBoxEnsureParams;
    type Answer = shapes::CloudBoxCreateResult;
    type Error = CloudBoxesEnsureError;
}
pub struct CloudBoxesWake;
impl Method for CloudBoxesWake {
    const NAME: &'static str = names::CLOUD_BOXES_WAKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::CloudBoxWakeResult;
    type Error = CloudBoxesWakeError;
}
pub struct CloudBoxesSleep;
impl Method for CloudBoxesSleep {
    const NAME: &'static str = names::CLOUD_BOXES_SLEEP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::CloudBoxResult;
    type Error = CloudBoxesSleepError;
}
pub struct CloudBoxesRename;
impl Method for CloudBoxesRename {
    const NAME: &'static str = names::CLOUD_BOXES_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CloudBoxRenameParams;
    type Answer = shapes::CloudBoxResult;
    type Error = CloudBoxesRenameError;
}
pub struct CloudBoxesDelete;
impl Method for CloudBoxesDelete {
    const NAME: &'static str = names::CLOUD_BOXES_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::CloudBoxDeleteResult;
    type Error = CloudBoxesDeleteError;
}
pub struct CloudBoxesRemove;
impl Method for CloudBoxesRemove {
    const NAME: &'static str = names::CLOUD_BOXES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudBoxRemoveParams;
    type Answer = shapes::CloudBoxRemoveResult;
    type Error = CloudBoxesRemoveError;
}
pub struct BudgetList;
impl Method for BudgetList {
    const NAME: &'static str = names::BUDGET_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BudgetListResult;
    type Error = BudgetListError;
}
pub struct BudgetSet;
impl Method for BudgetSet {
    const NAME: &'static str = names::BUDGET_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BudgetSetParams;
    type Answer = shapes::BudgetChangeResult;
    type Error = BudgetSetError;
}
pub struct BudgetRemove;
impl Method for BudgetRemove {
    const NAME: &'static str = names::BUDGET_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BudgetRemoveParams;
    type Answer = shapes::BudgetChangeResult;
    type Error = BudgetRemoveError;
}
pub struct ModelUsageList;
impl Method for ModelUsageList {
    const NAME: &'static str = names::MODEL_USAGE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelUsageListParams;
    type Answer = shapes::ModelUsageListResult;
    type Error = ModelUsageListError;
}
pub struct UsageSummary;
impl Method for UsageSummary {
    const NAME: &'static str = names::USAGE_SUMMARY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::UsageSummaryParams;
    type Answer = shapes::UsageSummaryResult;
    type Error = UsageSummaryError;
}
pub struct ModelAccountGet;
impl Method for ModelAccountGet {
    const NAME: &'static str = names::MODEL_ACCOUNT_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelAccountParams;
    type Answer = shapes::ModelAccountView;
    type Error = ModelAccountGetError;
}
pub struct ModelAccountSetKey;
impl Method for ModelAccountSetKey {
    const NAME: &'static str = names::MODEL_ACCOUNT_SET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ModelAccountSetKeyParams;
    type Answer = shapes::ModelAccountChangeResult;
    type Error = ModelAccountSetKeyError;
}
pub struct ModelAccountClearKey;
impl Method for ModelAccountClearKey {
    const NAME: &'static str = names::MODEL_ACCOUNT_CLEAR_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelAccountClearKeyParams;
    type Answer = shapes::ModelAccountChangeResult;
    type Error = ModelAccountClearKeyError;
}
pub struct ComputeAccounts;
impl Method for ComputeAccounts {
    const NAME: &'static str = names::COMPUTE_ACCOUNTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeAccountsError;
}
pub struct ComputeConnect;
impl Method for ComputeConnect {
    const NAME: &'static str = names::COMPUTE_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeConnectParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeConnectError;
}
pub struct ComputeDisconnect;
impl Method for ComputeDisconnect {
    const NAME: &'static str = names::COMPUTE_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeDisconnectParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeDisconnectError;
}
pub struct ComputePrices;
impl Method for ComputePrices {
    const NAME: &'static str = names::COMPUTE_PRICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ComputePrices;
    type Error = ComputePricesError;
}
pub struct ComputeOffers;
impl Method for ComputeOffers {
    const NAME: &'static str = names::COMPUTE_OFFERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeCloudParams;
    type Answer = shapes::ComputeOffers;
    type Error = ComputeOffersError;
}
pub struct ComputeGroups;
impl Method for ComputeGroups {
    const NAME: &'static str = names::COMPUTE_GROUPS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeCloudParams;
    type Answer = shapes::ComputeGroups;
    type Error = ComputeGroupsError;
}
pub struct ComputeGroup;
impl Method for ComputeGroup {
    const NAME: &'static str = names::COMPUTE_GROUP;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeGroup;
    type Error = ComputeGroupError;
}
pub struct ComputeStart;
impl Method for ComputeStart {
    const NAME: &'static str = names::COMPUTE_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = shapes::ComputeStartParams;
    type Answer = shapes::ComputeGroup;
    type Error = ComputeStartError;
}
pub struct ComputeStop;
impl Method for ComputeStop {
    const NAME: &'static str = names::COMPUTE_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeStopResult;
    type Error = ComputeStopError;
}
pub struct ComputeAddresses;
impl Method for ComputeAddresses {
    const NAME: &'static str = names::COMPUTE_ADDRESSES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeAddresses;
    type Error = ComputeAddressesError;
}
pub struct ComputeRun;
impl Method for ComputeRun {
    const NAME: &'static str = names::COMPUTE_RUN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Plus("seconds", Duration::from_millis(150000));
    type Params = shapes::ComputeRunParams;
    type Answer = shapes::ComputeRunResult;
    type Error = ComputeRunError;
}
pub struct ComputeStartJob;
impl Method for ComputeStartJob {
    const NAME: &'static str = names::COMPUTE_START_JOB;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeStartJobParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ComputeStartJobError;
}
pub struct ComputeReadJob;
impl Method for ComputeReadJob {
    const NAME: &'static str = names::COMPUTE_READ_JOB;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeReadJobParams;
    type Answer = shapes::ComputeJobRead;
    type Error = ComputeReadJobError;
}
pub struct ComputeStopJob;
impl Method for ComputeStopJob {
    const NAME: &'static str = names::COMPUTE_STOP_JOB;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeJobParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ComputeStopJobError;
}
