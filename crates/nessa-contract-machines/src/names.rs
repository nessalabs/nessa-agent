use crate::shapes::{
    AgentAccountKind, AgentAccountSignIn, AgentAccountState, AgentLaunchSource,
    AgentRuntimeInvalidReason, AgentRuntimeNoteKind, AgentRuntimeState, AgentRuntimeUpdate,
    AgentRuntimeUpdateTrouble, AgentStartedSource, AwsChangeAction, AwsDatabaseSize,
    AwsGatewaySize, AwsMadeState, AwsProfileKind, AwsSetupOffer, AwsSetupStep, AwsSignInCause,
    AwsSignInStep, BoatRuntimeSelection, Cloud, CloudBoxRefusedFor, CloudBoxState, ComputeCloud,
    ComputeJobState, ComputeMachineState, FolderCallAction, HandoverSide, HandoverStage,
    HandoverWish, MachineEntryKind, MachinePlaceKind, ModelProviderName, ModelUsageOutcome,
    NativeHooksAgent, PairingAccountDevices, PairingActivationStop, PairingEnrollee,
    PairingInitiatorKind, PairingLinkingApply, PairingOwnerPhase, PairingTerminalCause,
    PairingTunnelMode, PairingTunnelStatus, PeerPhase, PeerSyncState, PhoneAlertEnvironment,
    PhoneAlertKind, SessionCopyStands, SessionWork, SimulatorButton, SimulatorPower,
    SimulatorsMissing, SimulatorsPart, VaultPassphraseChangeState, VaultState, VmLifetimeMode,
};

impl NativeHooksAgent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}
impl AgentLaunchSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
        }
    }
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
impl AgentRuntimeUpdate {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Possible => "possible",
            Self::Running => "running",
        }
    }
}
impl AgentRuntimeUpdateTrouble {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::NotEnough => "not_enough",
            Self::NotRecorded => "not_recorded",
        }
    }
}
impl AgentRuntimeNoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnthropicModelInSettings => "anthropic_model_in_settings",
            Self::ProviderCredentialsInShell => "provider_credentials_in_shell",
        }
    }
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
impl AgentAccountState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Removing => "removing",
        }
    }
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
impl SessionCopyStands {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Held => "held",
            Self::Open => "open",
        }
    }
}
impl SessionWork {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Going => "going",
            Self::There => "there",
            Self::Returning => "returning",
        }
    }
}
impl FolderCallAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::List => "list",
            Self::Read => "read",
            Self::Write => "write",
            Self::Edit => "edit",
        }
    }
}
impl HandoverSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Given => "given",
            Self::Received => "received",
        }
    }
}
impl HandoverStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Theirs => "theirs",
            Self::Returning => "returning",
            Self::Arriving => "arriving",
            Self::Here => "here",
            Self::Over => "over",
        }
    }
}
impl HandoverWish {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cancel => "cancel",
            Self::TakeBack => "take_back",
            Self::HandBack => "hand_back",
        }
    }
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
impl PairingTerminalCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CredentialRevoked => "credential_revoked",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Restarted => "restarted",
            Self::SignedOut => "signed_out",
        }
    }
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
impl PairingActivationStop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retryable => "retryable",
            Self::Permanent => "permanent",
        }
    }
}
impl PairingLinkingApply {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Started => "started",
            Self::Restarting => "restarting",
        }
    }
}
impl PairingTunnelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Named => "named",
        }
    }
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
impl PairingAccountDevices {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Always => "always",
        }
    }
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
impl VaultState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Locked => "locked",
            Self::Unlocked => "unlocked",
        }
    }
}
impl VaultPassphraseChangeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
        }
    }
}
impl Cloud {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Agent37 => "agent37",
        }
    }
}
impl MachinePlaceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Desktop => "desktop",
            Self::Documents => "documents",
            Self::Downloads => "downloads",
        }
    }
}
impl MachineEntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::File => "file",
        }
    }
}
impl AwsProfileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Keys => "keys",
            Self::SingleSignOn => "singleSignOn",
            Self::AssumedRole => "assumedRole",
            Self::Process => "process",
            Self::Other => "other",
        }
    }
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
impl AwsSetupOffer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
        }
    }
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
impl AwsGatewaySize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::T3Micro => "t3.micro",
            Self::T3Small => "t3.small",
            Self::T3Medium => "t3.medium",
            Self::T3Large => "t3.large",
        }
    }
}
impl AwsDatabaseSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DbT4gMicro => "db.t4g.micro",
            Self::DbT4gSmall => "db.t4g.small",
            Self::DbT4gMedium => "db.t4g.medium",
            Self::DbT4gLarge => "db.t4g.large",
        }
    }
}
impl AwsMadeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::Undoing => "undoing",
            Self::Undone => "undone",
            Self::Kept => "kept",
            Self::NotRemoved => "notRemoved",
        }
    }
}
impl AwsSignInStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Waiting => "waiting",
            Self::Finishing => "finishing",
            Self::Account => "account",
            Self::Role => "role",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}
impl AwsSignInCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::NotAllowed => "notAllowed",
            Self::Refused => "refused",
            Self::Unreachable => "unreachable",
            Self::UnknownAddress => "unknownAddress",
            Self::NoAccess => "noAccess",
            Self::NotSaved => "notSaved",
            Self::NotRecorded => "notRecorded",
        }
    }
}
impl CloudBoxState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asking => "asking",
            Self::SettingUp => "setting_up",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Sleeping => "sleeping",
            Self::Refused => "refused",
            Self::Removing => "removing",
            Self::Failed => "failed",
        }
    }
}
impl CloudBoxRefusedFor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::AnotherMachine => "another_machine",
            Self::NotAsAgreed => "not_as_agreed",
            Self::LostItsLabel => "lost_its_label",
        }
    }
}
impl VmLifetimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::After => "after",
        }
    }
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
impl ModelProviderName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
        }
    }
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
impl SimulatorPower {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::On => "on",
            Self::Stopping => "stopping",
        }
    }
}
impl SimulatorsMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::Silicon => "silicon",
            Self::Macos => "macos",
            Self::Xcode => "xcode",
            Self::XcodeOpened => "xcode_opened",
            Self::System => "system",
            Self::Phone => "phone",
            Self::Node => "node",
            Self::Helper => "helper",
        }
    }
}
impl SimulatorsPart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Phone => "phone",
            Self::Helper => "helper",
        }
    }
}
impl SimulatorButton {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Side => "side",
            Self::Delete => "delete",
            Self::Return => "return",
        }
    }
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
impl PhoneAlertEnvironment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }
}
impl PhoneAlertKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NeedsYou => "needsYou",
            Self::Finished => "finished",
            Self::Failed => "failed",
            Self::Handoff => "handoff",
        }
    }
}
