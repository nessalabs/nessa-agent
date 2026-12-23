#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, TimeLimit, UnlistedCode};

use crate::shapes;

pub mod names {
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
pub enum CloudBoxesRemoveError {
    VaultLocked,
    CloudBoxNotFound,
    CloudBoxNotActive,
    CloudBoxInUse,
    CloudBoxOnThisAccount,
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
pub struct AgentAccountList;
impl Method for AgentAccountList {
    const NAME: &'static str = names::AGENT_ACCOUNT_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentAccountListResult;
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = shapes::AgentRuntimeCommandErrorCode;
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
    type Error = shapes::AgentRuntimeCommandErrorCode;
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
    type Error = shapes::AgentRuntimeCommandErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = shapes::PairingErrorCode;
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
    type Error = UnlistedCode;
}
pub struct PeerEnroll;
impl Method for PeerEnroll {
    const NAME: &'static str = names::PEER_ENROLL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeerEnrollParams;
    type Answer = shapes::PeerGateway;
    type Error = shapes::PeerErrorCode;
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
    type Error = shapes::PeerErrorCode;
}
pub struct PeerForget;
impl Method for PeerForget {
    const NAME: &'static str = names::PEER_FORGET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeerForgetParams;
    type Answer = shapes::PeerGateway;
    type Error = shapes::PeerErrorCode;
}
pub struct PeerRelay;
impl Method for PeerRelay {
    const NAME: &'static str = names::PEER_RELAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeerRelayParams;
    type Answer = shapes::PeerGateway;
    type Error = shapes::PeerErrorCode;
}
pub struct PeerFollow;
impl Method for PeerFollow {
    const NAME: &'static str = names::PEER_FOLLOW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PeerFollowParams;
    type Answer = shapes::PeerFollowResult;
    type Error = shapes::PeerErrorCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = UnlistedCode;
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
    type Error = shapes::VaultErrorCode;
}
pub struct VaultSetup;
impl Method for VaultSetup {
    const NAME: &'static str = names::VAULT_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultStatus;
    type Error = shapes::VaultErrorCode;
}
pub struct VaultUnlock;
impl Method for VaultUnlock {
    const NAME: &'static str = names::VAULT_UNLOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultStatus;
    type Error = shapes::VaultErrorCode;
}
pub struct VaultChangePassphrase;
impl Method for VaultChangePassphrase {
    const NAME: &'static str = names::VAULT_CHANGE_PASSPHRASE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultPassphraseChangeStatus;
    type Error = shapes::VaultErrorCode;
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
    type Error = shapes::VaultErrorCode;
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
    type Error = shapes::VaultErrorCode;
}
pub struct VaultUnlockWithRecoveryCode;
impl Method for VaultUnlockWithRecoveryCode {
    const NAME: &'static str = names::VAULT_UNLOCK_WITH_RECOVERY_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VaultRecoveryCodeParams;
    type Answer = shapes::VaultStatus;
    type Error = shapes::VaultErrorCode;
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
    type Error = shapes::VaultErrorCode;
}
pub struct BoatStatus;
impl Method for BoatStatus {
    const NAME: &'static str = names::BOAT_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatSave;
impl Method for BoatSave {
    const NAME: &'static str = names::BOAT_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BoatSaveParams;
    type Answer = shapes::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatSignIn;
impl Method for BoatSignIn {
    const NAME: &'static str = names::BOAT_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatCancelSignIn;
impl Method for BoatCancelSignIn {
    const NAME: &'static str = names::BOAT_CANCEL_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = UnlistedCode;
}
pub struct BoatDisconnect;
impl Method for BoatDisconnect {
    const NAME: &'static str = names::BOAT_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = UnlistedCode;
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
    type Error = shapes::Agent37ErrorCode;
}
pub struct Agent37Save;
impl Method for Agent37Save {
    const NAME: &'static str = names::AGENT37_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::Agent37SaveParams;
    type Answer = shapes::Agent37Status;
    type Error = shapes::Agent37ErrorCode;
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
    type Error = shapes::Agent37ErrorCode;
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
    type Error = shapes::CloudErrorCode;
}
pub struct CloudChoose;
impl Method for CloudChoose {
    const NAME: &'static str = names::CLOUD_CHOOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CloudChooseParams;
    type Answer = shapes::CloudChoice;
    type Error = shapes::CloudErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
}
pub struct CloudAwsBegin;
impl Method for CloudAwsBegin {
    const NAME: &'static str = names::CLOUD_AWS_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupBeginParams;
    type Answer = shapes::AwsSetupResult;
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::AwsSetupErrorCode;
}
pub struct CloudAwsGateway;
impl Method for CloudAwsGateway {
    const NAME: &'static str = names::CLOUD_AWS_GATEWAY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupGatewayParams;
    type Answer = shapes::AwsSetupGatewayResult;
    type Error = shapes::AwsSetupErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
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
    type Error = shapes::CloudBoxErrorCode;
}
pub struct CloudBoxesRemove;
impl Method for CloudBoxesRemove {
    const NAME: &'static str = names::CLOUD_BOXES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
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
    type Error = shapes::BudgetErrorCode;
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
    type Error = shapes::BudgetErrorCode;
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
    type Error = shapes::BudgetErrorCode;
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
    type Error = shapes::BudgetErrorCode;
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
    type Error = shapes::BudgetErrorCode;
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
    type Error = shapes::ModelAccountErrorCode;
}
pub struct ModelAccountSetKey;
impl Method for ModelAccountSetKey {
    const NAME: &'static str = names::MODEL_ACCOUNT_SET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelAccountSetKeyParams;
    type Answer = shapes::ModelAccountChangeResult;
    type Error = shapes::ModelAccountErrorCode;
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
    type Error = shapes::ModelAccountErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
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
    type Error = shapes::ComputeErrorCode;
}
