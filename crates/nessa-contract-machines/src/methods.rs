#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const AGENT_ACCOUNTS_LIST: &str = "agentAccounts.list";
    pub const AGENT_ACCOUNTS_ADD: &str = "agentAccounts.add";
    pub const AGENT_ACCOUNTS_RENAME: &str = "agentAccounts.rename";
    pub const AGENT_ACCOUNTS_SET_DEFAULT: &str = "agentAccounts.setDefault";
    pub const AGENT_ACCOUNTS_SET_KEY: &str = "agentAccounts.setKey";
    pub const AGENT_ACCOUNTS_DELETE: &str = "agentAccounts.delete";
    pub const AGENT_ACCOUNTS_GET_SIGN_IN_COMMAND: &str = "agentAccounts.getSignInCommand";
    pub const AWAY_KEYS_LIST: &str = "awayKeys.list";
    pub const AWAY_KEYS_SET: &str = "awayKeys.set";
    pub const AWAY_KEYS_DELETE: &str = "awayKeys.delete";
    pub const AWAY_KEYS_LEND: &str = "awayKeys.lend";
    pub const SESSION_COPIES_GET: &str = "sessionCopies.get";
    pub const SESSION_COPIES_ADD: &str = "sessionCopies.add";
    pub const SESSION_COPIES_OPEN: &str = "sessionCopies.open";
    pub const SESSION_COPIES_CLOSE: &str = "sessionCopies.close";
    pub const SESSION_COPIES_PACK: &str = "sessionCopies.pack";
    pub const SESSION_COPIES_DELETE: &str = "sessionCopies.delete";
    pub const FOLDER_CALLS_TAKE: &str = "folderCalls.take";
    pub const FOLDER_CALLS_ANSWER: &str = "folderCalls.answer";
    pub const SESSION_PLACES_LIST: &str = "sessionPlaces.list";
    pub const SESSION_PLACES_MOVE: &str = "sessionPlaces.move";
    pub const HANDOVERS_LIST: &str = "handovers.list";
    pub const HANDOVERS_LIST_ASKS: &str = "handovers.listAsks";
    pub const HANDOVERS_START: &str = "handovers.start";
    pub const HANDOVERS_ACCEPT: &str = "handovers.accept";
    pub const HANDOVERS_DECLINE: &str = "handovers.decline";
    pub const HANDOVERS_END: &str = "handovers.end";
    pub const AGENTS_LIST: &str = "agents.list";
    pub const AGENTS_LIST_DETAILS: &str = "agents.listDetails";
    pub const AGENTS_APPLY_LAUNCH_SOURCES: &str = "agents.applyLaunchSources";
    pub const AGENTS_SET_LAUNCH_SOURCE: &str = "agents.setLaunchSource";
    pub const AGENTS_SET_NATIVE_HOOKS: &str = "agents.setNativeHooks";
    pub const AGENTS_FOLLOW: &str = "agents.follow";
    pub const AGENTS_LIST_RUNTIMES: &str = "agents.listRuntimes";
    pub const AGENTS_CHECK_RUNTIMES: &str = "agents.checkRuntimes";
    pub const AGENTS_UPDATE_RUNTIMES: &str = "agents.updateRuntimes";
    pub const AGENTS_SET_EXECUTABLE_PATH: &str = "agents.setExecutablePath";
    pub const AGENTS_SET_ENABLED: &str = "agents.setEnabled";
    pub const PHONES_GET_ENDPOINT: &str = "phones.getEndpoint";
    pub const PHONES_AUTHORIZE: &str = "phones.authorize";
    pub const PHONES_GET_AUTHORIZATION: &str = "phones.getAuthorization";
    pub const PHONE_ALERTS_SET: &str = "phoneAlerts.set";
    pub const PHONE_ALERTS_REMOVE: &str = "phoneAlerts.remove";
    pub const PAIRINGS_CREATE: &str = "pairings.create";
    pub const PAIRINGS_LIST: &str = "pairings.list";
    pub const PAIRINGS_GET: &str = "pairings.get";
    pub const PAIRINGS_APPROVE: &str = "pairings.approve";
    pub const PAIRINGS_DENY: &str = "pairings.deny";
    pub const PAIRINGS_CANCEL: &str = "pairings.cancel";
    pub const PAIRINGS_SET_LINKING: &str = "pairings.setLinking";
    pub const PAIRINGS_SET_TUNNEL: &str = "pairings.setTunnel";
    pub const PAIRINGS_GET_TUNNEL: &str = "pairings.getTunnel";
    pub const PAIRINGS_GET_ACCOUNT_DEVICES: &str = "pairings.getAccountDevices";
    pub const PAIRINGS_SET_ACCOUNT_DEVICES: &str = "pairings.setAccountDevices";
    pub const MACHINES_GET_OVERVIEW: &str = "machines.getOverview";
    pub const PEER_GATEWAYS_ADD: &str = "peerGateways.add";
    pub const PEER_GATEWAYS_LIST: &str = "peerGateways.list";
    pub const PEER_GATEWAYS_REMOVE: &str = "peerGateways.remove";
    pub const PEER_GATEWAYS_SET_RELAY: &str = "peerGateways.setRelay";
    pub const PEER_GATEWAYS_SET_COPIED: &str = "peerGateways.setCopied";
    pub const REMOTE_GATEWAYS_LIST: &str = "remoteGateways.list";
    pub const REMOTE_GATEWAYS_ADD: &str = "remoteGateways.add";
    pub const REMOTE_GATEWAYS_REMOVE: &str = "remoteGateways.remove";
    pub const REMOTE_GATEWAYS_GET_CREDENTIAL: &str = "remoteGateways.getCredential";
    pub const SECRETS_LIST: &str = "secrets.list";
    pub const SECRETS_SET: &str = "secrets.set";
    pub const SECRETS_LEND: &str = "secrets.lend";
    pub const SECRETS_REPLACE: &str = "secrets.replace";
    pub const SECRETS_REVOKE: &str = "secrets.revoke";
    pub const SECRETS_DELETE: &str = "secrets.delete";
    pub const VAULT_GET_STATUS: &str = "vault.getStatus";
    pub const VAULT_CREATE: &str = "vault.create";
    pub const VAULT_UNLOCK: &str = "vault.unlock";
    pub const VAULT_SET_PASSPHRASE: &str = "vault.setPassphrase";
    pub const VAULT_CREATE_RECOVERY_CODE: &str = "vault.createRecoveryCode";
    pub const VAULT_CONFIRM_RECOVERY_CODE: &str = "vault.confirmRecoveryCode";
    pub const VAULT_UNLOCK_WITH_RECOVERY_CODE: &str = "vault.unlockWithRecoveryCode";
    pub const VAULT_LOCK: &str = "vault.lock";
    pub const BOAT_GET_STATUS: &str = "boat.getStatus";
    pub const BOAT_CONNECT: &str = "boat.connect";
    pub const BOAT_SIGN_IN: &str = "boat.signIn";
    pub const BOAT_CANCEL_SIGN_IN: &str = "boat.cancelSignIn";
    pub const BOAT_DISCONNECT: &str = "boat.disconnect";
    pub const AGENT37_GET_STATUS: &str = "agent37.getStatus";
    pub const AGENT37_CONNECT: &str = "agent37.connect";
    pub const AGENT37_DISCONNECT: &str = "agent37.disconnect";
    pub const BOXES_GET_PROVIDER: &str = "boxes.getProvider";
    pub const BOXES_SET_PROVIDER: &str = "boxes.setProvider";
    pub const WORKTREES_GET_SETTINGS: &str = "worktrees.getSettings";
    pub const WORKTREES_SET_SETTINGS: &str = "worktrees.setSettings";
    pub const WORKTREES_LIST_SETUPS: &str = "worktrees.listSetups";
    pub const WORKTREES_SET_SETUP: &str = "worktrees.setSetup";
    pub const WORKTREES_LIST: &str = "worktrees.list";
    pub const WORKTREES_GET_CONTENTS: &str = "worktrees.getContents";
    pub const WORKTREES_REMOVE: &str = "worktrees.remove";
    pub const WORKTREES_RESTORE: &str = "worktrees.restore";
    pub const MACHINE_FOLDERS_LIST_PLACES: &str = "machineFolders.listPlaces";
    pub const MACHINE_FOLDERS_LIST: &str = "machineFolders.list";
    pub const MACHINE_FOLDERS_SEARCH: &str = "machineFolders.search";
    pub const MACHINE_FOLDERS_CREATE: &str = "machineFolders.create";
    pub const AWS_SETUP_LIST_PROFILES: &str = "awsSetup.listProfiles";
    pub const AWS_SETUP_BEGIN: &str = "awsSetup.begin";
    pub const AWS_SETUP_GET: &str = "awsSetup.get";
    pub const AWS_SETUP_PLAN: &str = "awsSetup.plan";
    pub const AWS_SETUP_GO_BACK: &str = "awsSetup.goBack";
    pub const AWS_SETUP_APPROVE: &str = "awsSetup.approve";
    pub const AWS_SETUP_DELETE: &str = "awsSetup.delete";
    pub const AWS_SETUP_RETRY: &str = "awsSetup.retry";
    pub const AWS_SETUP_CLOSE: &str = "awsSetup.close";
    pub const AWS_SETUP_GET_GATEWAY: &str = "awsSetup.getGateway";
    pub const AWS_SETUP_GET_TEMPLATE: &str = "awsSetup.getTemplate";
    pub const AWS_SIGN_IN_BEGIN: &str = "awsSignIn.begin";
    pub const AWS_SIGN_IN_RENEW: &str = "awsSignIn.renew";
    pub const AWS_SIGN_IN_GET: &str = "awsSignIn.get";
    pub const AWS_SIGN_IN_ANSWER: &str = "awsSignIn.answer";
    pub const AWS_SIGN_IN_CANCEL: &str = "awsSignIn.cancel";
    pub const BOXES_LIST: &str = "boxes.list";
    pub const BOXES_CREATE: &str = "boxes.create";
    pub const BOXES_ENSURE: &str = "boxes.ensure";
    pub const BOXES_WAKE: &str = "boxes.wake";
    pub const BOXES_SLEEP: &str = "boxes.sleep";
    pub const BOXES_RENAME: &str = "boxes.rename";
    pub const BOXES_DELETE: &str = "boxes.delete";
    pub const BOXES_REMOVE: &str = "boxes.remove";
    pub const BUDGETS_LIST: &str = "budgets.list";
    pub const BUDGETS_SET: &str = "budgets.set";
    pub const BUDGETS_DELETE: &str = "budgets.delete";
    pub const USAGE_LIST_MODEL_REQUESTS: &str = "usage.listModelRequests";
    pub const USAGE_GET_SUMMARY: &str = "usage.getSummary";
    pub const MODEL_KEYS_LIST: &str = "modelKeys.list";
    pub const MODEL_KEYS_SET: &str = "modelKeys.set";
    pub const MODEL_KEYS_DELETE: &str = "modelKeys.delete";
    pub const COMPUTE_ACCOUNTS_LIST: &str = "computeAccounts.list";
    pub const COMPUTE_ACCOUNTS_CONNECT: &str = "computeAccounts.connect";
    pub const COMPUTE_ACCOUNTS_DISCONNECT: &str = "computeAccounts.disconnect";
    pub const COMPUTE_PRICES_LIST: &str = "computePrices.list";
    pub const COMPUTE_OFFERS_LIST: &str = "computeOffers.list";
    pub const COMPUTE_GROUPS_LIST: &str = "computeGroups.list";
    pub const COMPUTE_GROUPS_GET: &str = "computeGroups.get";
    pub const COMPUTE_GROUPS_START: &str = "computeGroups.start";
    pub const COMPUTE_GROUPS_STOP: &str = "computeGroups.stop";
    pub const COMPUTE_GROUPS_LIST_ADDRESSES: &str = "computeGroups.listAddresses";
    pub const COMPUTE_GROUPS_RUN_SCRIPT: &str = "computeGroups.runScript";
    pub const COMPUTE_JOBS_START: &str = "computeJobs.start";
    pub const COMPUTE_JOBS_GET: &str = "computeJobs.get";
    pub const COMPUTE_JOBS_STOP: &str = "computeJobs.stop";
    pub const SIMULATORS_LIST: &str = "simulators.list";
    pub const SIMULATORS_GET_SCREEN: &str = "simulators.getScreen";
    pub const SIMULATORS_GET_PICTURE: &str = "simulators.getPicture";
    pub const SIMULATORS_WATCH: &str = "simulators.watch";
    pub const SIMULATORS_START: &str = "simulators.start";
    pub const SIMULATORS_STOP: &str = "simulators.stop";
    pub const SIMULATORS_TAP: &str = "simulators.tap";
    pub const SIMULATORS_DRAG: &str = "simulators.drag";
    pub const SIMULATORS_TOUCH: &str = "simulators.touch";
    pub const SIMULATORS_FOLD: &str = "simulators.fold";
    pub const SIMULATORS_TURN: &str = "simulators.turn";
    pub const SIMULATORS_GET_LOOK: &str = "simulators.getLook";
    pub const SIMULATORS_SET_LOOK: &str = "simulators.setLook";
    pub const SIMULATORS_TYPE: &str = "simulators.type";
    pub const SIMULATORS_PRESS: &str = "simulators.press";
    pub const SIMULATORS_REPAIR: &str = "simulators.repair";
    pub const SIMULATORS_INSTALL: &str = "simulators.install";
    pub const SIMULATORS_CANCEL_INSTALL: &str = "simulators.cancelInstall";
    pub const MESSAGES_GET_ACCESS: &str = "messages.getAccess";
    pub const MESSAGES_FIND_PEOPLE: &str = "messages.findPeople";
    pub const MESSAGES_GET_PERSON: &str = "messages.getPerson";
    pub const MESSAGES_LIST_TALKS: &str = "messages.listTalks";
    pub const MESSAGES_LIST: &str = "messages.list";
    pub const MESSAGES_SEND: &str = "messages.send";
    pub const ALL: &[&str] = &[
        AGENT_ACCOUNTS_LIST,
        AGENT_ACCOUNTS_ADD,
        AGENT_ACCOUNTS_RENAME,
        AGENT_ACCOUNTS_SET_DEFAULT,
        AGENT_ACCOUNTS_SET_KEY,
        AGENT_ACCOUNTS_DELETE,
        AGENT_ACCOUNTS_GET_SIGN_IN_COMMAND,
        AWAY_KEYS_LIST,
        AWAY_KEYS_SET,
        AWAY_KEYS_DELETE,
        AWAY_KEYS_LEND,
        SESSION_COPIES_GET,
        SESSION_COPIES_ADD,
        SESSION_COPIES_OPEN,
        SESSION_COPIES_CLOSE,
        SESSION_COPIES_PACK,
        SESSION_COPIES_DELETE,
        FOLDER_CALLS_TAKE,
        FOLDER_CALLS_ANSWER,
        SESSION_PLACES_LIST,
        SESSION_PLACES_MOVE,
        HANDOVERS_LIST,
        HANDOVERS_LIST_ASKS,
        HANDOVERS_START,
        HANDOVERS_ACCEPT,
        HANDOVERS_DECLINE,
        HANDOVERS_END,
        AGENTS_LIST,
        AGENTS_LIST_DETAILS,
        AGENTS_APPLY_LAUNCH_SOURCES,
        AGENTS_SET_LAUNCH_SOURCE,
        AGENTS_SET_NATIVE_HOOKS,
        AGENTS_FOLLOW,
        AGENTS_LIST_RUNTIMES,
        AGENTS_CHECK_RUNTIMES,
        AGENTS_UPDATE_RUNTIMES,
        AGENTS_SET_EXECUTABLE_PATH,
        AGENTS_SET_ENABLED,
        PHONES_GET_ENDPOINT,
        PHONES_AUTHORIZE,
        PHONES_GET_AUTHORIZATION,
        PHONE_ALERTS_SET,
        PHONE_ALERTS_REMOVE,
        PAIRINGS_CREATE,
        PAIRINGS_LIST,
        PAIRINGS_GET,
        PAIRINGS_APPROVE,
        PAIRINGS_DENY,
        PAIRINGS_CANCEL,
        PAIRINGS_SET_LINKING,
        PAIRINGS_SET_TUNNEL,
        PAIRINGS_GET_TUNNEL,
        PAIRINGS_GET_ACCOUNT_DEVICES,
        PAIRINGS_SET_ACCOUNT_DEVICES,
        MACHINES_GET_OVERVIEW,
        PEER_GATEWAYS_ADD,
        PEER_GATEWAYS_LIST,
        PEER_GATEWAYS_REMOVE,
        PEER_GATEWAYS_SET_RELAY,
        PEER_GATEWAYS_SET_COPIED,
        REMOTE_GATEWAYS_LIST,
        REMOTE_GATEWAYS_ADD,
        REMOTE_GATEWAYS_REMOVE,
        REMOTE_GATEWAYS_GET_CREDENTIAL,
        SECRETS_LIST,
        SECRETS_SET,
        SECRETS_LEND,
        SECRETS_REPLACE,
        SECRETS_REVOKE,
        SECRETS_DELETE,
        VAULT_GET_STATUS,
        VAULT_CREATE,
        VAULT_UNLOCK,
        VAULT_SET_PASSPHRASE,
        VAULT_CREATE_RECOVERY_CODE,
        VAULT_CONFIRM_RECOVERY_CODE,
        VAULT_UNLOCK_WITH_RECOVERY_CODE,
        VAULT_LOCK,
        BOAT_GET_STATUS,
        BOAT_CONNECT,
        BOAT_SIGN_IN,
        BOAT_CANCEL_SIGN_IN,
        BOAT_DISCONNECT,
        AGENT37_GET_STATUS,
        AGENT37_CONNECT,
        AGENT37_DISCONNECT,
        BOXES_GET_PROVIDER,
        BOXES_SET_PROVIDER,
        WORKTREES_GET_SETTINGS,
        WORKTREES_SET_SETTINGS,
        WORKTREES_LIST_SETUPS,
        WORKTREES_SET_SETUP,
        WORKTREES_LIST,
        WORKTREES_GET_CONTENTS,
        WORKTREES_REMOVE,
        WORKTREES_RESTORE,
        MACHINE_FOLDERS_LIST_PLACES,
        MACHINE_FOLDERS_LIST,
        MACHINE_FOLDERS_SEARCH,
        MACHINE_FOLDERS_CREATE,
        AWS_SETUP_LIST_PROFILES,
        AWS_SETUP_BEGIN,
        AWS_SETUP_GET,
        AWS_SETUP_PLAN,
        AWS_SETUP_GO_BACK,
        AWS_SETUP_APPROVE,
        AWS_SETUP_DELETE,
        AWS_SETUP_RETRY,
        AWS_SETUP_CLOSE,
        AWS_SETUP_GET_GATEWAY,
        AWS_SETUP_GET_TEMPLATE,
        AWS_SIGN_IN_BEGIN,
        AWS_SIGN_IN_RENEW,
        AWS_SIGN_IN_GET,
        AWS_SIGN_IN_ANSWER,
        AWS_SIGN_IN_CANCEL,
        BOXES_LIST,
        BOXES_CREATE,
        BOXES_ENSURE,
        BOXES_WAKE,
        BOXES_SLEEP,
        BOXES_RENAME,
        BOXES_DELETE,
        BOXES_REMOVE,
        BUDGETS_LIST,
        BUDGETS_SET,
        BUDGETS_DELETE,
        USAGE_LIST_MODEL_REQUESTS,
        USAGE_GET_SUMMARY,
        MODEL_KEYS_LIST,
        MODEL_KEYS_SET,
        MODEL_KEYS_DELETE,
        COMPUTE_ACCOUNTS_LIST,
        COMPUTE_ACCOUNTS_CONNECT,
        COMPUTE_ACCOUNTS_DISCONNECT,
        COMPUTE_PRICES_LIST,
        COMPUTE_OFFERS_LIST,
        COMPUTE_GROUPS_LIST,
        COMPUTE_GROUPS_GET,
        COMPUTE_GROUPS_START,
        COMPUTE_GROUPS_STOP,
        COMPUTE_GROUPS_LIST_ADDRESSES,
        COMPUTE_GROUPS_RUN_SCRIPT,
        COMPUTE_JOBS_START,
        COMPUTE_JOBS_GET,
        COMPUTE_JOBS_STOP,
        SIMULATORS_LIST,
        SIMULATORS_GET_SCREEN,
        SIMULATORS_GET_PICTURE,
        SIMULATORS_WATCH,
        SIMULATORS_START,
        SIMULATORS_STOP,
        SIMULATORS_TAP,
        SIMULATORS_DRAG,
        SIMULATORS_TOUCH,
        SIMULATORS_FOLD,
        SIMULATORS_TURN,
        SIMULATORS_GET_LOOK,
        SIMULATORS_SET_LOOK,
        SIMULATORS_TYPE,
        SIMULATORS_PRESS,
        SIMULATORS_REPAIR,
        SIMULATORS_INSTALL,
        SIMULATORS_CANCEL_INSTALL,
        MESSAGES_GET_ACCESS,
        MESSAGES_FIND_PEOPLE,
        MESSAGES_GET_PERSON,
        MESSAGES_LIST_TALKS,
        MESSAGES_LIST,
        MESSAGES_SEND,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsListError {}
impl ErrorCode for AgentAccountsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsAddError {
    AccountLimitReached,
    AccountNotFound,
    AgentUnavailable,
    LabelTaken,
}
impl ErrorCode for AgentAccountsAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountLimitReached => "account_limit_reached",
            Self::AccountNotFound => "account_not_found",
            Self::AgentUnavailable => "agent_unavailable",
            Self::LabelTaken => "label_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsRenameError {
    AccountNotFound,
    LabelTaken,
}
impl ErrorCode for AgentAccountsRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotFound => "account_not_found",
            Self::LabelTaken => "label_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsSetDefaultError {
    AccountNotActive,
    AccountNotFound,
}
impl ErrorCode for AgentAccountsSetDefaultError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsSetKeyError {
    AccountNotActive,
    AccountNotFound,
    AgentUnavailable,
}
impl ErrorCode for AgentAccountsSetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
            Self::AgentUnavailable => "agent_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsDeleteError {
    AccountNotFound,
}
impl ErrorCode for AgentAccountsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotFound => "account_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccountsGetSignInCommandError {
    AccountNotActive,
    AccountNotFound,
    AgentNotInstalled,
    AgentSignsInWithItsProvider,
    AgentUnavailable,
}
impl ErrorCode for AgentAccountsGetSignInCommandError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AccountNotActive => "account_not_active",
            Self::AccountNotFound => "account_not_found",
            Self::AgentNotInstalled => "agent_not_installed",
            Self::AgentSignsInWithItsProvider => "agent_signs_in_with_its_provider",
            Self::AgentUnavailable => "agent_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeysListError {
    VaultLocked,
}
impl ErrorCode for AwayKeysListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeysSetError {
    AuditUnavailable,
    AwayKeyNotTaken,
    VaultLocked,
}
impl ErrorCode for AwayKeysSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeysDeleteError {
    AuditUnavailable,
    AwayKeyNotTaken,
    VaultLocked,
}
impl ErrorCode for AwayKeysDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayKeysLendError {
    AuditUnavailable,
    AwayKeyNotTaken,
}
impl ErrorCode for AwayKeysLendError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::AwayKeyNotTaken => "away_key_not_taken",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesGetError {}
impl ErrorCode for SessionCopiesGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesAddError {
    AuditUnavailable,
    CopyNotNow,
    CopyUnfit,
}
impl ErrorCode for SessionCopiesAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::CopyNotNow => "copy_not_now",
            Self::CopyUnfit => "copy_unfit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesOpenError {
    AuditUnavailable,
    CopyNotNow,
}
impl ErrorCode for SessionCopiesOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::CopyNotNow => "copy_not_now",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesCloseError {
    AuditUnavailable,
    CopyAtWork,
    CopyNotNow,
}
impl ErrorCode for SessionCopiesCloseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::CopyAtWork => "copy_at_work",
            Self::CopyNotNow => "copy_not_now",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesPackError {
    CopyNotNow,
    CopyUnfit,
}
impl ErrorCode for SessionCopiesPackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CopyNotNow => "copy_not_now",
            Self::CopyUnfit => "copy_unfit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCopiesDeleteError {
    AuditUnavailable,
    CopyNotNow,
}
impl ErrorCode for SessionCopiesDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::CopyNotNow => "copy_not_now",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderCallsTakeError {}
impl ErrorCode for FolderCallsTakeError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderCallsAnswerError {}
impl ErrorCode for FolderCallsAnswerError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPlacesListError {}
impl ErrorCode for SessionPlacesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPlacesMoveError {
    AuditUnavailable,
    SessionNotFound,
}
impl ErrorCode for SessionPlacesMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversListError {}
impl ErrorCode for HandoversListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversListAsksError {}
impl ErrorCode for HandoversListAsksError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversStartError {
    AuditUnavailable,
    SessionNotFound,
}
impl ErrorCode for HandoversStartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversAcceptError {
    AuditUnavailable,
}
impl ErrorCode for HandoversAcceptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversDeclineError {
    AuditUnavailable,
}
impl ErrorCode for HandoversDeclineError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoversEndError {
    AuditUnavailable,
    SessionNotFound,
}
impl ErrorCode for HandoversEndError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsListError {}
impl ErrorCode for AgentsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsListDetailsError {}
impl ErrorCode for AgentsListDetailsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsApplyLaunchSourcesError {
    AgentRuntimeAuditFailed,
    GatewayCannotRestart,
}
impl ErrorCode for AgentsApplyLaunchSourcesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::GatewayCannotRestart => "gateway_cannot_restart",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsSetLaunchSourceError {
    AgentRuntimeAuditFailed,
    AgentRuntimeStorageFailed,
}
impl ErrorCode for AgentsSetLaunchSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsSetNativeHooksError {
    AgentRuntimeAuditFailed,
    AgentRuntimeStorageFailed,
}
impl ErrorCode for AgentsSetNativeHooksError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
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
pub enum AgentsListRuntimesError {}
impl ErrorCode for AgentsListRuntimesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsCheckRuntimesError {
    AgentRuntimeManaged,
    RateLimited(shapes::AgentRuntimeRateLimitedDetails),
}
impl ErrorCode for AgentsCheckRuntimesError {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsUpdateRuntimesError {
    AgentRuntimeAuditFailed,
    AgentRuntimeManaged,
}
impl ErrorCode for AgentsUpdateRuntimesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsSetExecutablePathError {
    AgentExecutableInvalid(shapes::AgentExecutableInvalidDetails),
    AgentRuntimeAuditFailed,
    AgentRuntimeManaged,
    AgentRuntimeStorageFailed,
}
impl ErrorCode for AgentsSetExecutablePathError {
    fn code(&self) -> &'static str {
        match self {
            Self::AgentExecutableInvalid(_) => "agent_executable_invalid",
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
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
    LaunchChanged,
    NotACatalogAgent,
}
impl ErrorCode for AgentsSetEnabledError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::LaunchChanged => "launch_changed",
            Self::NotACatalogAgent => "not_a_catalog_agent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhonesGetEndpointError {}
impl ErrorCode for PhonesGetEndpointError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhonesAuthorizeError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingLimitReached,
    PairingSlotOccupied,
}
impl ErrorCode for PhonesAuthorizeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingLimitReached => "pairing_limit_reached",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhonesGetAuthorizationError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PhonesGetAuthorizationError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneAlertsSetError {
    DeviceNotPaired,
    AuditUnavailable,
}
impl ErrorCode for PhoneAlertsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DeviceNotPaired => "device_not_paired",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneAlertsRemoveError {
    DeviceNotPaired,
    AuditUnavailable,
}
impl ErrorCode for PhoneAlertsRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DeviceNotPaired => "device_not_paired",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsCreateError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
    PairingLimitReached,
    PairingSlotOccupied,
}
impl ErrorCode for PairingsCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingLimitReached => "pairing_limit_reached",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsListError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PairingsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsGetError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PairingsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsApproveError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PairingsApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsDenyError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PairingsDenyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsCancelError {
    PairingNotFound,
    PairingConflict,
    PairingIneligible,
}
impl ErrorCode for PairingsCancelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsSetLinkingError {
    PairingAddressInUse,
    AuditUnavailable,
}
impl ErrorCode for PairingsSetLinkingError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsSetTunnelError {
    PairingAddressInUse,
    AuditUnavailable,
    PairingLinkingOff,
    PairingTunnelIncomplete,
}
impl ErrorCode for PairingsSetTunnelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::PairingTunnelIncomplete => "pairing_tunnel_incomplete",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsGetTunnelError {}
impl ErrorCode for PairingsGetTunnelError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsGetAccountDevicesError {}
impl ErrorCode for PairingsGetAccountDevicesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingsSetAccountDevicesError {
    PairingLinkingOff,
    AuditUnavailable,
}
impl ErrorCode for PairingsSetAccountDevicesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachinesGetOverviewError {}
impl ErrorCode for MachinesGetOverviewError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerGatewaysAddError {
    PeerUnreachable,
    PeerInvitationRefused,
    PeerWrongInvitation,
    PeerOwnGateway,
    PeerExists,
    PeerLimitReached,
    AuditUnavailable,
}
impl ErrorCode for PeerGatewaysAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::PeerExists => "peer_exists",
            Self::PeerLimitReached => "peer_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerGatewaysListError {}
impl ErrorCode for PeerGatewaysListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerGatewaysRemoveError {
    PeerNotFound,
    AuditUnavailable,
}
impl ErrorCode for PeerGatewaysRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotFound => "peer_not_found",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerGatewaysSetRelayError {
    PeerNotFound,
    AuditUnavailable,
}
impl ErrorCode for PeerGatewaysSetRelayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotFound => "peer_not_found",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerGatewaysSetCopiedError {
    PeerNotFound,
    AuditUnavailable,
}
impl ErrorCode for PeerGatewaysSetCopiedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PeerNotFound => "peer_not_found",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteGatewaysListError {
    VaultLocked,
}
impl ErrorCode for RemoteGatewaysListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteGatewaysAddError {
    VaultLocked,
    WrongGateway,
    RemoteExists,
    RemoteLimitReached,
    RemoteNoPort,
    AuditUnavailable,
}
impl ErrorCode for RemoteGatewaysAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::WrongGateway => "wrong_gateway",
            Self::RemoteExists => "remote_exists",
            Self::RemoteLimitReached => "remote_limit_reached",
            Self::RemoteNoPort => "remote_no_port",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteGatewaysRemoveError {
    VaultLocked,
    RemoteNotFound,
    AuditUnavailable,
}
impl ErrorCode for RemoteGatewaysRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::RemoteNotFound => "remote_not_found",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteGatewaysGetCredentialError {
    VaultLocked,
    RemoteNotFound,
}
impl ErrorCode for RemoteGatewaysGetCredentialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::RemoteNotFound => "remote_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsListError {}
impl ErrorCode for SecretsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsSetError {
    AuditUnavailable,
    SecretLimitReached,
    SecretNameTaken,
    VaultLocked,
}
impl ErrorCode for SecretsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SecretLimitReached => "secret_limit_reached",
            Self::SecretNameTaken => "secret_name_taken",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsLendError {
    AuditUnavailable,
    SecretNotFound,
    VaultLocked,
}
impl ErrorCode for SecretsLendError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SecretNotFound => "secret_not_found",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsReplaceError {
    AuditUnavailable,
    SecretLimitReached,
    SecretNotFound,
    VaultLocked,
}
impl ErrorCode for SecretsReplaceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SecretLimitReached => "secret_limit_reached",
            Self::SecretNotFound => "secret_not_found",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsRevokeError {
    AuditUnavailable,
    SecretNotFound,
    VaultLocked,
}
impl ErrorCode for SecretsRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SecretNotFound => "secret_not_found",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsDeleteError {
    AuditUnavailable,
    SecretNotFound,
    VaultLocked,
}
impl ErrorCode for SecretsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::SecretNotFound => "secret_not_found",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultGetStatusError {}
impl ErrorCode for VaultGetStatusError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultCreateError {
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultPassphrasePolicy,
    VaultAlreadyConfigured,
    VaultLimitReached,
    VaultDeviceKeyUnavailable,
    VaultRecoveryCodeNeeded,
}
impl ErrorCode for VaultCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultLimitReached => "vault_limit_reached",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultUnlockError {
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultPassphrasePolicy,
    VaultWrongPassphrase,
    VaultCooldown,
    VaultDeviceKeyMissing,
    VaultDeviceKeyUnavailable,
}
impl ErrorCode for VaultUnlockError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultDeviceKeyMissing => "vault_device_key_missing",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultSetPassphraseError {
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultPassphrasePolicy,
    VaultDeviceKeyUnavailable,
    VaultRecoveryCodeNeeded,
    VaultUnchanged,
    VaultUnchangedUnrecorded,
    VaultChangeUnconfirmed,
    VaultChangeUnconfirmedUnrecorded,
    VaultChangedUnrecorded,
}
impl ErrorCode for VaultSetPassphraseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultUnchanged => "vault_unchanged",
            Self::VaultUnchangedUnrecorded => "vault_unchanged_unrecorded",
            Self::VaultChangeUnconfirmed => "vault_change_unconfirmed",
            Self::VaultChangeUnconfirmedUnrecorded => "vault_change_unconfirmed_unrecorded",
            Self::VaultChangedUnrecorded => "vault_changed_unrecorded",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultCreateRecoveryCodeError {
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultPasswordChangeNeeded,
}
impl ErrorCode for VaultCreateRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultConfirmRecoveryCodeError {
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultLimitReached,
    VaultRecoveryCodeNeeded,
    VaultRecoveryCodeInvalid,
    VaultWrongRecoveryCode,
    VaultRecoveryCodeNotConfirmed,
    VaultPasswordChangeNeeded,
}
impl ErrorCode for VaultConfirmRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultLimitReached => "vault_limit_reached",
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
    VaultLocked,
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
    VaultRecoveryCodeInvalid,
    VaultWrongRecoveryCode,
}
impl ErrorCode for VaultUnlockWithRecoveryCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLockError {
    VaultConnectionClosed,
    VaultHeldElsewhere,
    AuditUnavailable,
}
impl ErrorCode for VaultLockError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatGetStatusError {
    BoatUnreachable,
}
impl ErrorCode for BoatGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatConnectError {
    VaultLocked,
    BoatEnvironmentBlocksCredentials,
    BoatResourceMissing,
    BoatUnreachable,
}
impl ErrorCode for BoatConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatEnvironmentBlocksCredentials => "boat_environment_blocks_credentials",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatSignInError {
    VaultLocked,
    BoatSignInUnavailable,
    BoatUnreachable,
}
impl ErrorCode for BoatSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatSignInUnavailable => "boat_sign_in_unavailable",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatCancelSignInError {
    BoatUnreachable,
}
impl ErrorCode for BoatCancelSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatDisconnectError {
    VaultLocked,
    BoatUnreachable,
}
impl ErrorCode for BoatDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoatUnreachable => "boat_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37GetStatusError {
    Agent37Unavailable,
}
impl ErrorCode for Agent37GetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::Agent37Unavailable => "agent37_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37ConnectError {
    VaultLocked,
    Agent37NotConnected,
    Agent37Unavailable,
    Agent37ResourceMissing,
    Agent37Unreachable,
}
impl ErrorCode for Agent37ConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConnected => "agent37_not_connected",
            Self::Agent37Unavailable => "agent37_unavailable",
            Self::Agent37ResourceMissing => "agent37_resource_missing",
            Self::Agent37Unreachable => "agent37_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent37DisconnectError {
    VaultLocked,
    Agent37NotConnected,
}
impl ErrorCode for Agent37DisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConnected => "agent37_not_connected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesGetProviderError {}
impl ErrorCode for BoxesGetProviderError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesSetProviderError {
    VaultLocked,
    BoxProviderNotConnected,
}
impl ErrorCode for BoxesSetProviderError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesGetSettingsError {}
impl ErrorCode for WorktreesGetSettingsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesSetSettingsError {}
impl ErrorCode for WorktreesSetSettingsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesListSetupsError {}
impl ErrorCode for WorktreesListSetupsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesSetSetupError {}
impl ErrorCode for WorktreesSetSetupError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesListError {}
impl ErrorCode for WorktreesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesGetContentsError {}
impl ErrorCode for WorktreesGetContentsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesRemoveError {}
impl ErrorCode for WorktreesRemoveError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreesRestoreError {}
impl ErrorCode for WorktreesRestoreError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineFoldersListPlacesError {}
impl ErrorCode for MachineFoldersListPlacesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineFoldersListError {
    PathNotFound,
    NotAFolder,
    FolderDenied,
}
impl ErrorCode for MachineFoldersListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::FolderDenied => "folder_denied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineFoldersSearchError {
    PathNotFound,
    NotAFolder,
    FolderDenied,
}
impl ErrorCode for MachineFoldersSearchError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::FolderDenied => "folder_denied",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineFoldersCreateError {
    PathNotFound,
    NotAFolder,
    FolderDenied,
    FolderExists,
    FolderNameRefused,
}
impl ErrorCode for MachineFoldersCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::FolderDenied => "folder_denied",
            Self::FolderExists => "folder_exists",
            Self::FolderNameRefused => "folder_name_refused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupListProfilesError {}
impl ErrorCode for AwsSetupListProfilesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupBeginError {
    AwsProfileUnknown,
    AwsRegionNeeded,
    AwsSignedOut,
    AwsDenied,
    AwsUnavailable,
    AwsStackStuck,
    AuditUnavailable,
}
impl ErrorCode for AwsSetupBeginError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsSignedOut => "aws_signed_out",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupGetError {}
impl ErrorCode for AwsSetupGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupPlanError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for AwsSetupPlanError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupGoBackError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for AwsSetupGoBackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupApproveError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for AwsSetupApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupDeleteError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for AwsSetupDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupRetryError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
}
impl ErrorCode for AwsSetupRetryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupCloseError {
    AuditUnavailable,
}
impl ErrorCode for AwsSetupCloseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupGetGatewayError {
    AwsSetupNotOpen,
    AwsSetupMovedOn,
    AwsDenied,
    AwsUnavailable,
    AwsStackStuck,
}
impl ErrorCode for AwsSetupGetGatewayError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSetupGetTemplateError {}
impl ErrorCode for AwsSetupGetTemplateError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSignInBeginError {
    AwsRegionUnknown,
    AuditUnavailable,
}
impl ErrorCode for AwsSignInBeginError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsRegionUnknown => "aws_region_unknown",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSignInRenewError {
    AwsProfileUnknown,
    AwsNoBrowserSignIn,
    AuditUnavailable,
}
impl ErrorCode for AwsSignInRenewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsNoBrowserSignIn => "aws_no_browser_sign_in",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSignInGetError {}
impl ErrorCode for AwsSignInGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSignInAnswerError {
    AwsSignInNotOpen,
    AwsSignInMovedOn,
    AuditUnavailable,
}
impl ErrorCode for AwsSignInAnswerError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSignInNotOpen => "aws_sign_in_not_open",
            Self::AwsSignInMovedOn => "aws_sign_in_moved_on",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwsSignInCancelError {
    AwsSignInNotOpen,
    AwsSignInMovedOn,
    AuditUnavailable,
}
impl ErrorCode for AwsSignInCancelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AwsSignInNotOpen => "aws_sign_in_not_open",
            Self::AwsSignInMovedOn => "aws_sign_in_moved_on",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesListError {}
impl ErrorCode for BoxesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesCreateError {
    VaultLocked,
    BoxProviderNotConnected,
    BoxOnAnotherAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxSeveralMachines,
    BoxNoClearAnswer,
    BoxNotActive,
    BoxBeingRemoved,
    BoxStopping,
    BoxNotRunning,
    BoxMachineGone,
    BoxAnotherMachine,
    BoxLostItsLabel,
    BoxStillBeingSetUp,
    BoxAdmissionRefused,
    BoxBootstrapFailed,
    BoxNotFound,
    BoxExists,
    BoxImageMissing,
    BoxNoRelease,
}
impl ErrorCode for BoxesCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxNotActive => "box_not_active",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxStopping => "box_stopping",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxAnotherMachine => "box_another_machine",
            Self::BoxLostItsLabel => "box_lost_its_label",
            Self::BoxStillBeingSetUp => "box_still_being_set_up",
            Self::BoxAdmissionRefused => "box_admission_refused",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
            Self::BoxNotFound => "box_not_found",
            Self::BoxExists => "box_exists",
            Self::BoxImageMissing => "box_image_missing",
            Self::BoxNoRelease => "box_no_release",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesEnsureError {
    VaultLocked,
    BoxProviderNotConnected,
    BoxOnAnotherAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxSeveralMachines,
    BoxNoClearAnswer,
    BoxNotActive,
    BoxBeingRemoved,
    BoxStopping,
    BoxNotRunning,
    BoxMachineGone,
    BoxAnotherMachine,
    BoxLostItsLabel,
    BoxStillBeingSetUp,
    BoxAdmissionRefused,
    BoxBootstrapFailed,
    BoxImageMissing,
    BoxNoRelease,
}
impl ErrorCode for BoxesEnsureError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxNotActive => "box_not_active",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxStopping => "box_stopping",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxAnotherMachine => "box_another_machine",
            Self::BoxLostItsLabel => "box_lost_its_label",
            Self::BoxStillBeingSetUp => "box_still_being_set_up",
            Self::BoxAdmissionRefused => "box_admission_refused",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
            Self::BoxImageMissing => "box_image_missing",
            Self::BoxNoRelease => "box_no_release",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesWakeError {
    VaultLocked,
    BoxProviderNotConnected,
    BoxOnAnotherAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxSeveralMachines,
    BoxNoClearAnswer,
    BoxNotActive,
    BoxBeingRemoved,
    BoxStopping,
    BoxNotRunning,
    BoxMachineGone,
    BoxAnotherMachine,
    BoxLostItsLabel,
    BoxStillBeingSetUp,
    BoxAdmissionRefused,
    BoxBootstrapFailed,
    BoxNotFound,
}
impl ErrorCode for BoxesWakeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxNotActive => "box_not_active",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxStopping => "box_stopping",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxAnotherMachine => "box_another_machine",
            Self::BoxLostItsLabel => "box_lost_its_label",
            Self::BoxStillBeingSetUp => "box_still_being_set_up",
            Self::BoxAdmissionRefused => "box_admission_refused",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
            Self::BoxNotFound => "box_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesSleepError {
    VaultLocked,
    BoxProviderNotConnected,
    BoxOnAnotherAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxSeveralMachines,
    BoxNoClearAnswer,
    BoxNotFound,
    BoxNotActive,
    BoxActiveWork,
    BoxStopping,
    BoxStillRunning,
    BoxBeingRemoved,
    BoxNotRunning,
    BoxMachineGone,
    BoxBootstrapFailed,
}
impl ErrorCode for BoxesSleepError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxNotFound => "box_not_found",
            Self::BoxNotActive => "box_not_active",
            Self::BoxActiveWork => "box_active_work",
            Self::BoxStopping => "box_stopping",
            Self::BoxStillRunning => "box_still_running",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesRenameError {
    BoxNotFound,
    BoxBeingRemoved,
}
impl ErrorCode for BoxesRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BoxNotFound => "box_not_found",
            Self::BoxBeingRemoved => "box_being_removed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesDeleteError {
    VaultLocked,
    BoxProviderNotConnected,
    BoxOnAnotherAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxSeveralMachines,
    BoxNoClearAnswer,
    BoxNotFound,
    BoxNotActive,
    BoxInUse,
    BoxBeingRemoved,
    BoxMachineGone,
}
impl ErrorCode for BoxesDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxNotFound => "box_not_found",
            Self::BoxNotActive => "box_not_active",
            Self::BoxInUse => "box_in_use",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxMachineGone => "box_machine_gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxesRemoveError {
    VaultLocked,
    BoxNotFound,
    BoxNotActive,
    BoxInUse,
    BoxOnThisAccount,
    BoxNotOffered,
    BoxHeld,
    BoxSignInRefused,
    BoxNoFunds,
    BoxAccountNotReady,
    BoxNoClearAnswer,
}
impl ErrorCode for BoxesRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::BoxNotFound => "box_not_found",
            Self::BoxNotActive => "box_not_active",
            Self::BoxInUse => "box_in_use",
            Self::BoxOnThisAccount => "box_on_this_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetsListError {}
impl ErrorCode for BudgetsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetsSetError {
    BudgetSubjectNotFound,
    BudgetLimitReached,
}
impl ErrorCode for BudgetsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetLimitReached => "budget_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetsDeleteError {}
impl ErrorCode for BudgetsDeleteError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageListModelRequestsError {
    BudgetSubjectNotFound,
}
impl ErrorCode for UsageListModelRequestsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageGetSummaryError {
    UsageWindowTooLong,
    BudgetSubjectNotFound,
}
impl ErrorCode for UsageGetSummaryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::UsageWindowTooLong => "usage_window_too_long",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKeysListError {
    GroupNotFound,
}
impl ErrorCode for ModelKeysListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKeysSetError {
    GroupNotFound,
    ModelKeyRejected,
    ModelProviderUnanswered,
}
impl ErrorCode for ModelKeysSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKeysDeleteError {}
impl ErrorCode for ModelKeysDeleteError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeAccountsListError {
    ComputeStorageUnavailable,
    VaultLocked,
}
impl ErrorCode for ComputeAccountsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeAccountsConnectError {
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
impl ErrorCode for ComputeAccountsConnectError {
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
pub enum ComputeAccountsDisconnectError {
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
impl ErrorCode for ComputeAccountsDisconnectError {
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
pub enum ComputePricesListError {
    ComputeNotConfigured,
}
impl ErrorCode for ComputePricesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ComputeNotConfigured => "compute_not_configured",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputeOffersListError {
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
impl ErrorCode for ComputeOffersListError {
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
pub enum ComputeGroupsListError {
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
impl ErrorCode for ComputeGroupsListError {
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
pub enum ComputeGroupsGetError {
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
impl ErrorCode for ComputeGroupsGetError {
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
pub enum ComputeGroupsStartError {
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
impl ErrorCode for ComputeGroupsStartError {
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
pub enum ComputeGroupsStopError {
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
impl ErrorCode for ComputeGroupsStopError {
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
pub enum ComputeGroupsListAddressesError {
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
impl ErrorCode for ComputeGroupsListAddressesError {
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
pub enum ComputeGroupsRunScriptError {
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
impl ErrorCode for ComputeGroupsRunScriptError {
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
pub enum ComputeJobsStartError {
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
impl ErrorCode for ComputeJobsStartError {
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
pub enum ComputeJobsGetError {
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
impl ErrorCode for ComputeJobsGetError {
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
pub enum ComputeJobsStopError {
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
impl ErrorCode for ComputeJobsStopError {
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
pub enum SimulatorsListError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
}
impl ErrorCode for SimulatorsListError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsGetScreenError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsGetScreenError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsGetPictureError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsGetPictureError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsWatchError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsWatchError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsStartError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsStartError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsStopError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsStopError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsTapError {
    SimulatorElementGone,
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsTapError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorElementGone => "simulator_element_gone",
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsDragError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsDragError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsTouchError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsTouchError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsFoldError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsFoldError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsTurnError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsTurnError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsGetLookError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsGetLookError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsSetLookError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsSetLookError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsTypeError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsTypeError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsPressError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsPressError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsRepairError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorNotFound,
    SimulatorOff,
    SimulatorStopped,
    SimulatorTouchOff,
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsRepairError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsInstallError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
    SimulatorsNotReady(shapes::SimulatorsNotReadyDetails),
}
impl ErrorCode for SimulatorsInstallError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
            Self::SimulatorsNotReady(_) => "simulators_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
            Self::SimulatorsNotReady(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorsCancelInstallError {
    SimulatorFailed(shapes::SimulatorFailedDetails),
}
impl ErrorCode for SimulatorsCancelInstallError {
    fn code(&self) -> &'static str {
        match self {
            Self::SimulatorFailed(_) => "simulator_failed",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::SimulatorFailed(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessagesGetAccessError {}
impl ErrorCode for MessagesGetAccessError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesFindPeopleError {
    MessagesFailed(shapes::MessagesFailedDetails),
    MessagesNotReady(shapes::MessagesNotReadyDetails),
}
impl ErrorCode for MessagesFindPeopleError {
    fn code(&self) -> &'static str {
        match self {
            Self::MessagesFailed(_) => "messages_failed",
            Self::MessagesNotReady(_) => "messages_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::MessagesFailed(details) => Some(json!(details)),
            Self::MessagesNotReady(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesGetPersonError {
    MessagesFailed(shapes::MessagesFailedDetails),
    MessagesNotReady(shapes::MessagesNotReadyDetails),
}
impl ErrorCode for MessagesGetPersonError {
    fn code(&self) -> &'static str {
        match self {
            Self::MessagesFailed(_) => "messages_failed",
            Self::MessagesNotReady(_) => "messages_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::MessagesFailed(details) => Some(json!(details)),
            Self::MessagesNotReady(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesListTalksError {
    MessagesFailed(shapes::MessagesFailedDetails),
    MessagesNotReady(shapes::MessagesNotReadyDetails),
}
impl ErrorCode for MessagesListTalksError {
    fn code(&self) -> &'static str {
        match self {
            Self::MessagesFailed(_) => "messages_failed",
            Self::MessagesNotReady(_) => "messages_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::MessagesFailed(details) => Some(json!(details)),
            Self::MessagesNotReady(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesListError {
    MessagesFailed(shapes::MessagesFailedDetails),
    MessagesNobodyFound,
    MessagesNotReady(shapes::MessagesNotReadyDetails),
}
impl ErrorCode for MessagesListError {
    fn code(&self) -> &'static str {
        match self {
            Self::MessagesFailed(_) => "messages_failed",
            Self::MessagesNobodyFound => "messages_nobody_found",
            Self::MessagesNotReady(_) => "messages_not_ready",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::MessagesFailed(details) => Some(json!(details)),
            Self::MessagesNotReady(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagesSendError {
    MessagesNotSent(shapes::MessagesNotSentDetails),
}
impl ErrorCode for MessagesSendError {
    fn code(&self) -> &'static str {
        match self {
            Self::MessagesNotSent(_) => "messages_not_sent",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::MessagesNotSent(details) => Some(json!(details)),
        }
    }
}
pub struct AgentAccountsList;
impl Method for AgentAccountsList {
    const NAME: &'static str = names::AGENT_ACCOUNTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentAccountsListResult;
    type Error = AgentAccountsListError;
}
pub struct AgentAccountsAdd;
impl Method for AgentAccountsAdd {
    const NAME: &'static str = names::AGENT_ACCOUNTS_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsAddParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountsAddError;
}
pub struct AgentAccountsRename;
impl Method for AgentAccountsRename {
    const NAME: &'static str = names::AGENT_ACCOUNTS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsRenameParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountsRenameError;
}
pub struct AgentAccountsSetDefault;
impl Method for AgentAccountsSetDefault {
    const NAME: &'static str = names::AGENT_ACCOUNTS_SET_DEFAULT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsSetDefaultParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AgentAccountsSetDefaultError;
}
pub struct AgentAccountsSetKey;
impl Method for AgentAccountsSetKey {
    const NAME: &'static str = names::AGENT_ACCOUNTS_SET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsSetKeyParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountsSetKeyError;
}
pub struct AgentAccountsDelete;
impl Method for AgentAccountsDelete {
    const NAME: &'static str = names::AGENT_ACCOUNTS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsDeleteParams;
    type Answer = shapes::AgentAccount;
    type Error = AgentAccountsDeleteError;
}
pub struct AgentAccountsGetSignInCommand;
impl Method for AgentAccountsGetSignInCommand {
    const NAME: &'static str = names::AGENT_ACCOUNTS_GET_SIGN_IN_COMMAND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentAccountsGetSignInCommandParams;
    type Answer = shapes::AgentAccountsGetSignInCommandResult;
    type Error = AgentAccountsGetSignInCommandError;
}
pub struct AwayKeysList;
impl Method for AwayKeysList {
    const NAME: &'static str = names::AWAY_KEYS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeysListError;
}
pub struct AwayKeysSet;
impl Method for AwayKeysSet {
    const NAME: &'static str = names::AWAY_KEYS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeySetParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeysSetError;
}
pub struct AwayKeysDelete;
impl Method for AwayKeysDelete {
    const NAME: &'static str = names::AWAY_KEYS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeyDeleteParams;
    type Answer = shapes::AwayKeys;
    type Error = AwayKeysDeleteError;
}
pub struct AwayKeysLend;
impl Method for AwayKeysLend {
    const NAME: &'static str = names::AWAY_KEYS_LEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwayKeyLendParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AwayKeysLendError;
}
pub struct SessionCopiesGet;
impl Method for SessionCopiesGet {
    const NAME: &'static str = names::SESSION_COPIES_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionCopiesGetParams;
    type Answer = shapes::SessionCopy;
    type Error = SessionCopiesGetError;
}
pub struct SessionCopiesAdd;
impl Method for SessionCopiesAdd {
    const NAME: &'static str = names::SESSION_COPIES_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionCopiesAddParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionCopiesAddError;
}
pub struct SessionCopiesOpen;
impl Method for SessionCopiesOpen {
    const NAME: &'static str = names::SESSION_COPIES_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionCopiesOpenParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionCopiesOpenError;
}
pub struct SessionCopiesClose;
impl Method for SessionCopiesClose {
    const NAME: &'static str = names::SESSION_COPIES_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionCopiesCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionCopiesCloseError;
}
pub struct SessionCopiesPack;
impl Method for SessionCopiesPack {
    const NAME: &'static str = names::SESSION_COPIES_PACK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionCopiesPackParams;
    type Answer = shapes::SessionCopiesPackResult;
    type Error = SessionCopiesPackError;
}
pub struct SessionCopiesDelete;
impl Method for SessionCopiesDelete {
    const NAME: &'static str = names::SESSION_COPIES_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionCopiesDeleteParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionCopiesDeleteError;
}
pub struct FolderCallsTake;
impl Method for FolderCallsTake {
    const NAME: &'static str = names::FOLDER_CALLS_TAKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::FolderCallsTakeParams;
    type Answer = shapes::FolderCallsTakeResult;
    type Error = FolderCallsTakeError;
}
pub struct FolderCallsAnswer;
impl Method for FolderCallsAnswer {
    const NAME: &'static str = names::FOLDER_CALLS_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderCallsAnswerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = FolderCallsAnswerError;
}
pub struct SessionPlacesList;
impl Method for SessionPlacesList {
    const NAME: &'static str = names::SESSION_PLACES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::SessionPlaceList;
    type Error = SessionPlacesListError;
}
pub struct SessionPlacesMove;
impl Method for SessionPlacesMove {
    const NAME: &'static str = names::SESSION_PLACES_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionPlacesMoveParams;
    type Answer = shapes::SessionPlacesMoveResult;
    type Error = SessionPlacesMoveError;
}
pub struct HandoversList;
impl Method for HandoversList {
    const NAME: &'static str = names::HANDOVERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::HandoverList;
    type Error = HandoversListError;
}
pub struct HandoversListAsks;
impl Method for HandoversListAsks {
    const NAME: &'static str = names::HANDOVERS_LIST_ASKS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = NoParams;
    type Answer = shapes::HandoverAskList;
    type Error = HandoversListAsksError;
}
pub struct HandoversStart;
impl Method for HandoversStart {
    const NAME: &'static str = names::HANDOVERS_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::HandoversStartParams;
    type Answer = shapes::HandoverResult;
    type Error = HandoversStartError;
}
pub struct HandoversAccept;
impl Method for HandoversAccept {
    const NAME: &'static str = names::HANDOVERS_ACCEPT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::HandoversAcceptParams;
    type Answer = shapes::HandoverResult;
    type Error = HandoversAcceptError;
}
pub struct HandoversDecline;
impl Method for HandoversDecline {
    const NAME: &'static str = names::HANDOVERS_DECLINE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::HandoversDeclineParams;
    type Answer = shapes::HandoverResult;
    type Error = HandoversDeclineError;
}
pub struct HandoversEnd;
impl Method for HandoversEnd {
    const NAME: &'static str = names::HANDOVERS_END;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::HandoversEndParams;
    type Answer = shapes::HandoverResult;
    type Error = HandoversEndError;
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
pub struct AgentsListDetails;
impl Method for AgentsListDetails {
    const NAME: &'static str = names::AGENTS_LIST_DETAILS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentsListDetailsResult;
    type Error = AgentsListDetailsError;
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
pub struct AgentsListRuntimes;
impl Method for AgentsListRuntimes {
    const NAME: &'static str = names::AGENTS_LIST_RUNTIMES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AgentsListRuntimesResult;
    type Error = AgentsListRuntimesError;
}
pub struct AgentsCheckRuntimes;
impl Method for AgentsCheckRuntimes {
    const NAME: &'static str = names::AGENTS_CHECK_RUNTIMES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsCheckRuntimesParams;
    type Answer = shapes::AgentsCheckRuntimesResult;
    type Error = AgentsCheckRuntimesError;
}
pub struct AgentsUpdateRuntimes;
impl Method for AgentsUpdateRuntimes {
    const NAME: &'static str = names::AGENTS_UPDATE_RUNTIMES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AgentsUpdateRuntimesParams;
    type Answer = shapes::AgentsUpdateRuntimesResult;
    type Error = AgentsUpdateRuntimesError;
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
pub struct PhonesGetEndpoint;
impl Method for PhonesGetEndpoint {
    const NAME: &'static str = names::PHONES_GET_ENDPOINT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhonesGetEndpointParams;
    type Answer = shapes::PhoneDiscovery;
    type Error = PhonesGetEndpointError;
}
pub struct PhonesAuthorize;
impl Method for PhonesAuthorize {
    const NAME: &'static str = names::PHONES_AUTHORIZE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhonesAuthorizeParams;
    type Answer = shapes::PhoneAuthorizationStatus;
    type Error = PhonesAuthorizeError;
}
pub struct PhonesGetAuthorization;
impl Method for PhonesGetAuthorization {
    const NAME: &'static str = names::PHONES_GET_AUTHORIZATION;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhonesGetAuthorizationParams;
    type Answer = shapes::PhoneAuthorizationStatus;
    type Error = PhonesGetAuthorizationError;
}
pub struct PhoneAlertsSet;
impl Method for PhoneAlertsSet {
    const NAME: &'static str = names::PHONE_ALERTS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhoneAlertsSetParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = PhoneAlertsSetError;
}
pub struct PhoneAlertsRemove;
impl Method for PhoneAlertsRemove {
    const NAME: &'static str = names::PHONE_ALERTS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PhoneAlertsRemoveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = PhoneAlertsRemoveError;
}
pub struct PairingsCreate;
impl Method for PairingsCreate {
    const NAME: &'static str = names::PAIRINGS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingsCreateParams;
    type Answer = shapes::PairingsCreateResult;
    type Error = PairingsCreateError;
}
pub struct PairingsList;
impl Method for PairingsList {
    const NAME: &'static str = names::PAIRINGS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PairingsListResult;
    type Error = PairingsListError;
}
pub struct PairingsGet;
impl Method for PairingsGet {
    const NAME: &'static str = names::PAIRINGS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingsGetError;
}
pub struct PairingsApprove;
impl Method for PairingsApprove {
    const NAME: &'static str = names::PAIRINGS_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingsApproveParams;
    type Answer = shapes::PairingsApproveResult;
    type Error = PairingsApproveError;
}
pub struct PairingsDeny;
impl Method for PairingsDeny {
    const NAME: &'static str = names::PAIRINGS_DENY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingsDenyError;
}
pub struct PairingsCancel;
impl Method for PairingsCancel {
    const NAME: &'static str = names::PAIRINGS_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingInvitationParams;
    type Answer = shapes::PairingOwnerStatus;
    type Error = PairingsCancelError;
}
pub struct PairingsSetLinking;
impl Method for PairingsSetLinking {
    const NAME: &'static str = names::PAIRINGS_SET_LINKING;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingsSetLinkingParams;
    type Answer = shapes::PairingsSetLinkingResult;
    type Error = PairingsSetLinkingError;
}
pub struct PairingsSetTunnel;
impl Method for PairingsSetTunnel {
    const NAME: &'static str = names::PAIRINGS_SET_TUNNEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingsSetTunnelParams;
    type Answer = shapes::PairingsSetTunnelResult;
    type Error = PairingsSetTunnelError;
}
pub struct PairingsGetTunnel;
impl Method for PairingsGetTunnel {
    const NAME: &'static str = names::PAIRINGS_GET_TUNNEL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PairingsGetTunnelResult;
    type Error = PairingsGetTunnelError;
}
pub struct PairingsGetAccountDevices;
impl Method for PairingsGetAccountDevices {
    const NAME: &'static str = names::PAIRINGS_GET_ACCOUNT_DEVICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PairingsGetAccountDevicesResult;
    type Error = PairingsGetAccountDevicesError;
}
pub struct PairingsSetAccountDevices;
impl Method for PairingsSetAccountDevices {
    const NAME: &'static str = names::PAIRINGS_SET_ACCOUNT_DEVICES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PairingsSetAccountDevicesParams;
    type Answer = shapes::PairingsSetAccountDevicesResult;
    type Error = PairingsSetAccountDevicesError;
}
pub struct MachinesGetOverview;
impl Method for MachinesGetOverview {
    const NAME: &'static str = names::MACHINES_GET_OVERVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::MachinesGetOverviewResult;
    type Error = MachinesGetOverviewError;
}
pub struct PeerGatewaysAdd;
impl Method for PeerGatewaysAdd {
    const NAME: &'static str = names::PEER_GATEWAYS_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::PeerGatewaysAddParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerGatewaysAddError;
}
pub struct PeerGatewaysList;
impl Method for PeerGatewaysList {
    const NAME: &'static str = names::PEER_GATEWAYS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PeerGatewaysListResult;
    type Error = PeerGatewaysListError;
}
pub struct PeerGatewaysRemove;
impl Method for PeerGatewaysRemove {
    const NAME: &'static str = names::PEER_GATEWAYS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerGatewaysRemoveParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerGatewaysRemoveError;
}
pub struct PeerGatewaysSetRelay;
impl Method for PeerGatewaysSetRelay {
    const NAME: &'static str = names::PEER_GATEWAYS_SET_RELAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerGatewaysSetRelayParams;
    type Answer = shapes::PeerGateway;
    type Error = PeerGatewaysSetRelayError;
}
pub struct PeerGatewaysSetCopied;
impl Method for PeerGatewaysSetCopied {
    const NAME: &'static str = names::PEER_GATEWAYS_SET_COPIED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::PeerGatewaysSetCopiedParams;
    type Answer = shapes::PeerGatewaysSetCopiedResult;
    type Error = PeerGatewaysSetCopiedError;
}
pub struct RemoteGatewaysList;
impl Method for RemoteGatewaysList {
    const NAME: &'static str = names::REMOTE_GATEWAYS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::RemoteGatewaysListResult;
    type Error = RemoteGatewaysListError;
}
pub struct RemoteGatewaysAdd;
impl Method for RemoteGatewaysAdd {
    const NAME: &'static str = names::REMOTE_GATEWAYS_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteGatewaysAddParams;
    type Answer = shapes::RemoteGateway;
    type Error = RemoteGatewaysAddError;
}
pub struct RemoteGatewaysRemove;
impl Method for RemoteGatewaysRemove {
    const NAME: &'static str = names::REMOTE_GATEWAYS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteIdParams;
    type Answer = shapes::RemoteGateway;
    type Error = RemoteGatewaysRemoveError;
}
pub struct RemoteGatewaysGetCredential;
impl Method for RemoteGatewaysGetCredential {
    const NAME: &'static str = names::REMOTE_GATEWAYS_GET_CREDENTIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RemoteIdParams;
    type Answer = shapes::RemoteGatewaysGetCredentialResult;
    type Error = RemoteGatewaysGetCredentialError;
}
pub struct SecretsList;
impl Method for SecretsList {
    const NAME: &'static str = names::SECRETS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretListParams;
    type Answer = shapes::Secrets;
    type Error = SecretsListError;
}
pub struct SecretsSet;
impl Method for SecretsSet {
    const NAME: &'static str = names::SECRETS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretSetParams;
    type Answer = shapes::Secrets;
    type Error = SecretsSetError;
}
pub struct SecretsLend;
impl Method for SecretsLend {
    const NAME: &'static str = names::SECRETS_LEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretLendParams;
    type Answer = shapes::Secrets;
    type Error = SecretsLendError;
}
pub struct SecretsReplace;
impl Method for SecretsReplace {
    const NAME: &'static str = names::SECRETS_REPLACE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretReplaceParams;
    type Answer = shapes::Secrets;
    type Error = SecretsReplaceError;
}
pub struct SecretsRevoke;
impl Method for SecretsRevoke {
    const NAME: &'static str = names::SECRETS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretRevokeParams;
    type Answer = shapes::Secrets;
    type Error = SecretsRevokeError;
}
pub struct SecretsDelete;
impl Method for SecretsDelete {
    const NAME: &'static str = names::SECRETS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SecretDeleteParams;
    type Answer = shapes::Secrets;
    type Error = SecretsDeleteError;
}
pub struct VaultGetStatus;
impl Method for VaultGetStatus {
    const NAME: &'static str = names::VAULT_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultGetStatusError;
}
pub struct VaultCreate;
impl Method for VaultCreate {
    const NAME: &'static str = names::VAULT_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultStatus;
    type Error = VaultCreateError;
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
pub struct VaultSetPassphrase;
impl Method for VaultSetPassphrase {
    const NAME: &'static str = names::VAULT_SET_PASSPHRASE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::VaultPassphraseParams;
    type Answer = shapes::VaultPassphraseChangeStatus;
    type Error = VaultSetPassphraseError;
}
pub struct VaultCreateRecoveryCode;
impl Method for VaultCreateRecoveryCode {
    const NAME: &'static str = names::VAULT_CREATE_RECOVERY_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VaultRecoveryCode;
    type Error = VaultCreateRecoveryCodeError;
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
pub struct BoatGetStatus;
impl Method for BoatGetStatus {
    const NAME: &'static str = names::BOAT_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = NoParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatGetStatusError;
}
pub struct BoatConnect;
impl Method for BoatConnect {
    const NAME: &'static str = names::BOAT_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::BoatConnectParams;
    type Answer = shapes::BoatStatus;
    type Error = BoatConnectError;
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
pub struct Agent37GetStatus;
impl Method for Agent37GetStatus {
    const NAME: &'static str = names::AGENT37_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::Agent37Status;
    type Error = Agent37GetStatusError;
}
pub struct Agent37Connect;
impl Method for Agent37Connect {
    const NAME: &'static str = names::AGENT37_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::Agent37ConnectParams;
    type Answer = shapes::Agent37Status;
    type Error = Agent37ConnectError;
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
pub struct BoxesGetProvider;
impl Method for BoxesGetProvider {
    const NAME: &'static str = names::BOXES_GET_PROVIDER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudChoice;
    type Error = BoxesGetProviderError;
}
pub struct BoxesSetProvider;
impl Method for BoxesSetProvider {
    const NAME: &'static str = names::BOXES_SET_PROVIDER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::BoxesSetProviderParams;
    type Answer = shapes::CloudChoice;
    type Error = BoxesSetProviderError;
}
pub struct WorktreesGetSettings;
impl Method for WorktreesGetSettings {
    const NAME: &'static str = names::WORKTREES_GET_SETTINGS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorktreeSettings;
    type Error = WorktreesGetSettingsError;
}
pub struct WorktreesSetSettings;
impl Method for WorktreesSetSettings {
    const NAME: &'static str = names::WORKTREES_SET_SETTINGS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorktreeSettingsChange;
    type Answer = shapes::WorktreeSettings;
    type Error = WorktreesSetSettingsError;
}
pub struct WorktreesListSetups;
impl Method for WorktreesListSetups {
    const NAME: &'static str = names::WORKTREES_LIST_SETUPS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorktreesListSetupsResult;
    type Error = WorktreesListSetupsError;
}
pub struct WorktreesSetSetup;
impl Method for WorktreesSetSetup {
    const NAME: &'static str = names::WORKTREES_SET_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorktreesSetSetupParams;
    type Answer = shapes::WorktreeSetup;
    type Error = WorktreesSetSetupError;
}
pub struct WorktreesList;
impl Method for WorktreesList {
    const NAME: &'static str = names::WORKTREES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorktreesListResult;
    type Error = WorktreesListError;
}
pub struct WorktreesGetContents;
impl Method for WorktreesGetContents {
    const NAME: &'static str = names::WORKTREES_GET_CONTENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::WorktreesGetContentsParams;
    type Answer = shapes::WorktreeContents;
    type Error = WorktreesGetContentsError;
}
pub struct WorktreesRemove;
impl Method for WorktreesRemove {
    const NAME: &'static str = names::WORKTREES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::WorktreesRemoveParams;
    type Answer = shapes::WorktreesRemoveResult;
    type Error = WorktreesRemoveError;
}
pub struct WorktreesRestore;
impl Method for WorktreesRestore {
    const NAME: &'static str = names::WORKTREES_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::WorktreesRestoreParams;
    type Answer = shapes::WorktreesRestoreResult;
    type Error = WorktreesRestoreError;
}
pub struct MachineFoldersListPlaces;
impl Method for MachineFoldersListPlaces {
    const NAME: &'static str = names::MACHINE_FOLDERS_LIST_PLACES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::MachineFoldersListPlacesResult;
    type Error = MachineFoldersListPlacesError;
}
pub struct MachineFoldersList;
impl Method for MachineFoldersList {
    const NAME: &'static str = names::MACHINE_FOLDERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::MachineFoldersListParams;
    type Answer = shapes::MachineFoldersListResult;
    type Error = MachineFoldersListError;
}
pub struct MachineFoldersSearch;
impl Method for MachineFoldersSearch {
    const NAME: &'static str = names::MACHINE_FOLDERS_SEARCH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::MachineFoldersSearchParams;
    type Answer = shapes::MachineFoldersSearchResult;
    type Error = MachineFoldersSearchError;
}
pub struct MachineFoldersCreate;
impl Method for MachineFoldersCreate {
    const NAME: &'static str = names::MACHINE_FOLDERS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::MachineFoldersCreateParams;
    type Answer = shapes::MachineEntry;
    type Error = MachineFoldersCreateError;
}
pub struct AwsSetupListProfiles;
impl Method for AwsSetupListProfiles {
    const NAME: &'static str = names::AWS_SETUP_LIST_PROFILES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwsSetupListProfilesResult;
    type Error = AwsSetupListProfilesError;
}
pub struct AwsSetupBegin;
impl Method for AwsSetupBegin {
    const NAME: &'static str = names::AWS_SETUP_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::AwsSetupBeginParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupBeginError;
}
pub struct AwsSetupGet;
impl Method for AwsSetupGet {
    const NAME: &'static str = names::AWS_SETUP_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwsSetupGetResult;
    type Error = AwsSetupGetError;
}
pub struct AwsSetupPlan;
impl Method for AwsSetupPlan {
    const NAME: &'static str = names::AWS_SETUP_PLAN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPlanParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupPlanError;
}
pub struct AwsSetupGoBack;
impl Method for AwsSetupGoBack {
    const NAME: &'static str = names::AWS_SETUP_GO_BACK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupGoBackError;
}
pub struct AwsSetupApprove;
impl Method for AwsSetupApprove {
    const NAME: &'static str = names::AWS_SETUP_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupApproveError;
}
pub struct AwsSetupDelete;
impl Method for AwsSetupDelete {
    const NAME: &'static str = names::AWS_SETUP_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupDeleteError;
}
pub struct AwsSetupRetry;
impl Method for AwsSetupRetry {
    const NAME: &'static str = names::AWS_SETUP_RETRY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupPressParams;
    type Answer = shapes::AwsSetupResult;
    type Error = AwsSetupRetryError;
}
pub struct AwsSetupClose;
impl Method for AwsSetupClose {
    const NAME: &'static str = names::AWS_SETUP_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = AwsSetupCloseError;
}
pub struct AwsSetupGetGateway;
impl Method for AwsSetupGetGateway {
    const NAME: &'static str = names::AWS_SETUP_GET_GATEWAY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::AwsSetupGetGatewayParams;
    type Answer = shapes::AwsSetupGetGatewayResult;
    type Error = AwsSetupGetGatewayError;
}
pub struct AwsSetupGetTemplate;
impl Method for AwsSetupGetTemplate {
    const NAME: &'static str = names::AWS_SETUP_GET_TEMPLATE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSetupGetTemplateParams;
    type Answer = shapes::AwsSetupGetTemplateResult;
    type Error = AwsSetupGetTemplateError;
}
pub struct AwsSignInBegin;
impl Method for AwsSignInBegin {
    const NAME: &'static str = names::AWS_SIGN_IN_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSignInBeginParams;
    type Answer = shapes::AwsSignInResult;
    type Error = AwsSignInBeginError;
}
pub struct AwsSignInRenew;
impl Method for AwsSignInRenew {
    const NAME: &'static str = names::AWS_SIGN_IN_RENEW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSignInRenewParams;
    type Answer = shapes::AwsSignInResult;
    type Error = AwsSignInRenewError;
}
pub struct AwsSignInGet;
impl Method for AwsSignInGet {
    const NAME: &'static str = names::AWS_SIGN_IN_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AwsSignInGetResult;
    type Error = AwsSignInGetError;
}
pub struct AwsSignInAnswer;
impl Method for AwsSignInAnswer {
    const NAME: &'static str = names::AWS_SIGN_IN_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSignInAnswerParams;
    type Answer = shapes::AwsSignInResult;
    type Error = AwsSignInAnswerError;
}
pub struct AwsSignInCancel;
impl Method for AwsSignInCancel {
    const NAME: &'static str = names::AWS_SIGN_IN_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AwsSignInCancelParams;
    type Answer = shapes::AwsSignInResult;
    type Error = AwsSignInCancelError;
}
pub struct BoxesList;
impl Method for BoxesList {
    const NAME: &'static str = names::BOXES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::BoxesListResult;
    type Error = BoxesListError;
}
pub struct BoxesCreate;
impl Method for BoxesCreate {
    const NAME: &'static str = names::BOXES_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::BoxesCreateParams;
    type Answer = shapes::CloudBoxCreateResult;
    type Error = BoxesCreateError;
}
pub struct BoxesEnsure;
impl Method for BoxesEnsure {
    const NAME: &'static str = names::BOXES_ENSURE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(240000));
    type Params = shapes::BoxesEnsureParams;
    type Answer = shapes::CloudBoxCreateResult;
    type Error = BoxesEnsureError;
}
pub struct BoxesWake;
impl Method for BoxesWake {
    const NAME: &'static str = names::BOXES_WAKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::BoxesWakeResult;
    type Error = BoxesWakeError;
}
pub struct BoxesSleep;
impl Method for BoxesSleep {
    const NAME: &'static str = names::BOXES_SLEEP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::CloudBoxResult;
    type Error = BoxesSleepError;
}
pub struct BoxesRename;
impl Method for BoxesRename {
    const NAME: &'static str = names::BOXES_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BoxesRenameParams;
    type Answer = shapes::CloudBoxResult;
    type Error = BoxesRenameError;
}
pub struct BoxesDelete;
impl Method for BoxesDelete {
    const NAME: &'static str = names::BOXES_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::CloudBoxIdParams;
    type Answer = shapes::BoxesDeleteResult;
    type Error = BoxesDeleteError;
}
pub struct BoxesRemove;
impl Method for BoxesRemove {
    const NAME: &'static str = names::BOXES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::BoxesRemoveParams;
    type Answer = shapes::BoxesRemoveResult;
    type Error = BoxesRemoveError;
}
pub struct BudgetsList;
impl Method for BudgetsList {
    const NAME: &'static str = names::BUDGETS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BudgetsListParams;
    type Answer = shapes::BudgetsListResult;
    type Error = BudgetsListError;
}
pub struct BudgetsSet;
impl Method for BudgetsSet {
    const NAME: &'static str = names::BUDGETS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BudgetsSetParams;
    type Answer = shapes::BudgetChangeResult;
    type Error = BudgetsSetError;
}
pub struct BudgetsDelete;
impl Method for BudgetsDelete {
    const NAME: &'static str = names::BUDGETS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BudgetsDeleteParams;
    type Answer = shapes::BudgetChangeResult;
    type Error = BudgetsDeleteError;
}
pub struct UsageListModelRequests;
impl Method for UsageListModelRequests {
    const NAME: &'static str = names::USAGE_LIST_MODEL_REQUESTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::UsageListModelRequestsParams;
    type Answer = shapes::UsageListModelRequestsResult;
    type Error = UsageListModelRequestsError;
}
pub struct UsageGetSummary;
impl Method for UsageGetSummary {
    const NAME: &'static str = names::USAGE_GET_SUMMARY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("usage.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::UsageGetSummaryParams;
    type Answer = shapes::UsageGetSummaryResult;
    type Error = UsageGetSummaryError;
}
pub struct ModelKeysList;
impl Method for ModelKeysList {
    const NAME: &'static str = names::MODEL_KEYS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelKeysListParams;
    type Answer = shapes::ModelAccountView;
    type Error = ModelKeysListError;
}
pub struct ModelKeysSet;
impl Method for ModelKeysSet {
    const NAME: &'static str = names::MODEL_KEYS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ModelKeysSetParams;
    type Answer = shapes::ModelAccountChangeResult;
    type Error = ModelKeysSetError;
}
pub struct ModelKeysDelete;
impl Method for ModelKeysDelete {
    const NAME: &'static str = names::MODEL_KEYS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("account.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ModelKeysDeleteParams;
    type Answer = shapes::ModelAccountChangeResult;
    type Error = ModelKeysDeleteError;
}
pub struct ComputeAccountsList;
impl Method for ComputeAccountsList {
    const NAME: &'static str = names::COMPUTE_ACCOUNTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeAccountsListError;
}
pub struct ComputeAccountsConnect;
impl Method for ComputeAccountsConnect {
    const NAME: &'static str = names::COMPUTE_ACCOUNTS_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeConnectParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeAccountsConnectError;
}
pub struct ComputeAccountsDisconnect;
impl Method for ComputeAccountsDisconnect {
    const NAME: &'static str = names::COMPUTE_ACCOUNTS_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeDisconnectParams;
    type Answer = shapes::ComputeAccounts;
    type Error = ComputeAccountsDisconnectError;
}
pub struct ComputePricesList;
impl Method for ComputePricesList {
    const NAME: &'static str = names::COMPUTE_PRICES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ComputePrices;
    type Error = ComputePricesListError;
}
pub struct ComputeOffersList;
impl Method for ComputeOffersList {
    const NAME: &'static str = names::COMPUTE_OFFERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeCloudParams;
    type Answer = shapes::ComputeOffers;
    type Error = ComputeOffersListError;
}
pub struct ComputeGroupsList;
impl Method for ComputeGroupsList {
    const NAME: &'static str = names::COMPUTE_GROUPS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeCloudParams;
    type Answer = shapes::ComputeGroups;
    type Error = ComputeGroupsListError;
}
pub struct ComputeGroupsGet;
impl Method for ComputeGroupsGet {
    const NAME: &'static str = names::COMPUTE_GROUPS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeGroup;
    type Error = ComputeGroupsGetError;
}
pub struct ComputeGroupsStart;
impl Method for ComputeGroupsStart {
    const NAME: &'static str = names::COMPUTE_GROUPS_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = shapes::ComputeStartParams;
    type Answer = shapes::ComputeGroup;
    type Error = ComputeGroupsStartError;
}
pub struct ComputeGroupsStop;
impl Method for ComputeGroupsStop {
    const NAME: &'static str = names::COMPUTE_GROUPS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeStopResult;
    type Error = ComputeGroupsStopError;
}
pub struct ComputeGroupsListAddresses;
impl Method for ComputeGroupsListAddresses {
    const NAME: &'static str = names::COMPUTE_GROUPS_LIST_ADDRESSES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(2700000));
    type Params = shapes::ComputeGroupParams;
    type Answer = shapes::ComputeAddresses;
    type Error = ComputeGroupsListAddressesError;
}
pub struct ComputeGroupsRunScript;
impl Method for ComputeGroupsRunScript {
    const NAME: &'static str = names::COMPUTE_GROUPS_RUN_SCRIPT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Plus("seconds", Duration::from_millis(150000));
    type Params = shapes::ComputeRunParams;
    type Answer = shapes::ComputeRunResult;
    type Error = ComputeGroupsRunScriptError;
}
pub struct ComputeJobsStart;
impl Method for ComputeJobsStart {
    const NAME: &'static str = names::COMPUTE_JOBS_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeStartJobParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ComputeJobsStartError;
}
pub struct ComputeJobsGet;
impl Method for ComputeJobsGet {
    const NAME: &'static str = names::COMPUTE_JOBS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeReadJobParams;
    type Answer = shapes::ComputeJobRead;
    type Error = ComputeJobsGetError;
}
pub struct ComputeJobsStop;
impl Method for ComputeJobsStop {
    const NAME: &'static str = names::COMPUTE_JOBS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("compute.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::ComputeJobParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ComputeJobsStopError;
}
pub struct SimulatorsList;
impl Method for SimulatorsList {
    const NAME: &'static str = names::SIMULATORS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(65000));
    type Params = NoParams;
    type Answer = shapes::Simulators;
    type Error = SimulatorsListError;
}
pub struct SimulatorsGetScreen;
impl Method for SimulatorsGetScreen {
    const NAME: &'static str = names::SIMULATORS_GET_SCREEN;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorParams;
    type Answer = shapes::SimulatorScreen;
    type Error = SimulatorsGetScreenError;
}
pub struct SimulatorsGetPicture;
impl Method for SimulatorsGetPicture {
    const NAME: &'static str = names::SIMULATORS_GET_PICTURE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorParams;
    type Answer = shapes::SimulatorPicture;
    type Error = SimulatorsGetPictureError;
}
pub struct SimulatorsWatch;
impl Method for SimulatorsWatch {
    const NAME: &'static str = names::SIMULATORS_WATCH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorParams;
    type Answer = shapes::LiveFeed;
    type Error = SimulatorsWatchError;
}
pub struct SimulatorsStart;
impl Method for SimulatorsStart {
    const NAME: &'static str = names::SIMULATORS_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(500000));
    type Params = shapes::SimulatorPowerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsStartError;
}
pub struct SimulatorsStop;
impl Method for SimulatorsStop {
    const NAME: &'static str = names::SIMULATORS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(500000));
    type Params = shapes::SimulatorPowerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsStopError;
}
pub struct SimulatorsTap;
impl Method for SimulatorsTap {
    const NAME: &'static str = names::SIMULATORS_TAP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorTapParams;
    type Answer = shapes::SimulatorSpot;
    type Error = SimulatorsTapError;
}
pub struct SimulatorsDrag;
impl Method for SimulatorsDrag {
    const NAME: &'static str = names::SIMULATORS_DRAG;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorDragParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsDragError;
}
pub struct SimulatorsTouch;
impl Method for SimulatorsTouch {
    const NAME: &'static str = names::SIMULATORS_TOUCH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorTouchParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsTouchError;
}
pub struct SimulatorsFold;
impl Method for SimulatorsFold {
    const NAME: &'static str = names::SIMULATORS_FOLD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorFoldParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsFoldError;
}
pub struct SimulatorsTurn;
impl Method for SimulatorsTurn {
    const NAME: &'static str = names::SIMULATORS_TURN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorTurnParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsTurnError;
}
pub struct SimulatorsGetLook;
impl Method for SimulatorsGetLook {
    const NAME: &'static str = names::SIMULATORS_GET_LOOK;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorParams;
    type Answer = shapes::SimulatorLook;
    type Error = SimulatorsGetLookError;
}
pub struct SimulatorsSetLook;
impl Method for SimulatorsSetLook {
    const NAME: &'static str = names::SIMULATORS_SET_LOOK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorSetLookParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsSetLookError;
}
pub struct SimulatorsType;
impl Method for SimulatorsType {
    const NAME: &'static str = names::SIMULATORS_TYPE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorTypeParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsTypeError;
}
pub struct SimulatorsPress;
impl Method for SimulatorsPress {
    const NAME: &'static str = names::SIMULATORS_PRESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorPressParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsPressError;
}
pub struct SimulatorsRepair;
impl Method for SimulatorsRepair {
    const NAME: &'static str = names::SIMULATORS_REPAIR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(400000));
    type Params = shapes::SimulatorPowerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsRepairError;
}
pub struct SimulatorsInstall;
impl Method for SimulatorsInstall {
    const NAME: &'static str = names::SIMULATORS_INSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(100000));
    type Params = shapes::SimulatorsInstallParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsInstallError;
}
pub struct SimulatorsCancelInstall;
impl Method for SimulatorsCancelInstall {
    const NAME: &'static str = names::SIMULATORS_CANCEL_INSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("simulators.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(130000));
    type Params = shapes::SimulatorsCancelInstallParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SimulatorsCancelInstallError;
}
pub struct MessagesGetAccess;
impl Method for MessagesGetAccess {
    const NAME: &'static str = names::MESSAGES_GET_ACCESS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(30000));
    type Params = NoParams;
    type Answer = shapes::MessagesAccess;
    type Error = MessagesGetAccessError;
}
pub struct MessagesFindPeople;
impl Method for MessagesFindPeople {
    const NAME: &'static str = names::MESSAGES_FIND_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(30000));
    type Params = shapes::MessagesFindPeopleParams;
    type Answer = shapes::MessagePeople;
    type Error = MessagesFindPeopleError;
}
pub struct MessagesGetPerson;
impl Method for MessagesGetPerson {
    const NAME: &'static str = names::MESSAGES_GET_PERSON;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(30000));
    type Params = shapes::MessagesGetPersonParams;
    type Answer = shapes::MessageContact;
    type Error = MessagesGetPersonError;
}
pub struct MessagesListTalks;
impl Method for MessagesListTalks {
    const NAME: &'static str = names::MESSAGES_LIST_TALKS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(30000));
    type Params = shapes::MessagesListTalksParams;
    type Answer = shapes::MessageTalks;
    type Error = MessagesListTalksError;
}
pub struct MessagesList;
impl Method for MessagesList {
    const NAME: &'static str = names::MESSAGES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(30000));
    type Params = shapes::MessagesListParams;
    type Answer = shapes::MessageEntries;
    type Error = MessagesListError;
}
pub struct MessagesSend;
impl Method for MessagesSend {
    const NAME: &'static str = names::MESSAGES_SEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("messages.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(80000));
    type Params = shapes::MessagesSendParams;
    type Answer = shapes::MessageSent;
    type Error = MessagesSendError;
}
