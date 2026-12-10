//! Reading an agent's readiness through a port the infrastructure fills in.
//! Use case -> `AgentProbe` (host questions); answers -> domain `Readiness`.
//! The port answers with a typed failure so "no" and "could not tell" stay apart.
//!
//! `SharedAgentReadiness` is what an entrypoint asks. It bounds what the
//! question costs: concurrent callers all want the same parameterless answer, so
//! one probe runs and they share it, and nobody waits for it past a deadline.
//!
//! ```text
//! agents.list -> the live choice, filled on the typed catalog
//! ```
//!
//! Arrows are pure reads. The file and the audit adapter are infrastructure.
mod account_policy;
mod accounts;
pub use account_policy::{
    AccountCaller, AccountManagement, AccountUseDecision, AccountUseFacts,
    AgentAccountManagementPolicyEvaluator, AgentAccountPolicyEvaluator,
};
pub use accounts::{
    account_environment, gateway_run, purpose_name, AccountChange, AccountCommandError,
    AccountEvidence, AccountFolders, AccountGate, AccountIds, AccountKey, AccountKeys,
    AccountLaunch, AccountLaunches, AccountLease, AccountProcessRecords, AccountSignOut,
    AccountStoreFailed, AccountView, AddAccount, AddedRequest, AdmissionParts, AgentAccountStore,
    AgentAccounts, AgentPrograms, ChangedBy, DefaultSet, FolderEntry, FolderFailed, GroupEnd,
    IdleHarnesses, Inserted, KeyFailed, KeyRequest, KeySet, LogoutOutcome, MarkedRemoving,
    NewProcessRecord, NoAccountKeys, NoAccountLaunches, NoAccountSignOut, NoAgentPrograms,
    NoIdleHarnesses, ProcessGroups, ProcessRecord, ProgramUnknown, Renamed, SetKey, SignInCommand,
    SignOutCommand, SignOutFailed, ACCOUNT_STORE_UNAVAILABLE, ACCOUNT_UNAVAILABLE, DEFAULT_LABEL,
    MAX_KEY_BYTES, MAX_OWN_ACCOUNTS, REMOVAL_RECHECK,
};
mod gateway_catalog;
pub use gateway_catalog::{CatalogWire, GatewayCatalog};
mod host_environment;
pub use host_environment::{
    Capture, CaptureFailure, CaptureGeneration, CaptureState, CapturedEnvironment, HostEnvironment,
    UncapturedEnvironment,
};
mod host_runtimes;
pub use host_runtimes::{
    AdmittedRuntime, CandidateFacts, CandidateRefusal, FileIdentity, HostRuntimes,
    RuntimeCommandRefusal, SharedHostRuntimes, UnresolvedHostRuntimes,
};
mod local_host_runtimes;
pub use local_host_runtimes::{
    parse_version, search_path, settled_status, HostRuntimeParts, HostRuntimeSettings, Inspection,
    LocalHostRuntimes, NoRuntimePins, RuntimePins, RuntimeProbe, VersionAnswer,
};
mod launch_sources;
pub use launch_sources::{
    ExecutablePin, LaunchSourceAudit, LaunchSourceAuditFailed, LaunchSourceChange,
    LaunchSourceChoice, LaunchSourceEvidence, LaunchSourcePhase, LaunchSourceRestart,
    LaunchSourceRestartPhase, LaunchSourceSelection, LaunchSourceSetting, StartedSource,
};
mod native_hooks;
mod ports;
mod runtime_commands;
pub use native_hooks::{
    CallerKindSource, NativeHooksAgent, NativeHooksAudit, NativeHooksChange, NativeHooksError,
    NativeHooksEvidence, NativeHooksPhase, NativeHooksSelection,
};
pub use ports::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
    AgentProbe, AgentProbeEvidence, LaunchLease, NoCredential, ProbeFailure,
};
pub use runtime_commands::{
    pin_executable, PinRefusal, PinStore, PinStoreFailure, RecheckCommands, RecheckRefusal,
    RECHECKS_PER_WINDOW, RECHECK_WINDOW,
};
mod readiness;
pub use readiness::ReadAgentReadiness;
mod shared_readiness;
mod sign_in_evidence;
pub use shared_readiness::{ReadingFailure, SharedAgentReadiness, READINESS_DEADLINE};
pub use sign_in_evidence::{RefusedSignIns, SignInEvidenceStore, SignInObserver};
