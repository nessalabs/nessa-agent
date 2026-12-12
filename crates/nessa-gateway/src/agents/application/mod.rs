//! Reading an agent's readiness through a port the infrastructure fills in.
//! Use case -> `AgentProbe` (host questions); answers -> domain `Readiness`.
//! The port answers with a typed failure so "no" and "could not tell" stay apart.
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
    AccountLaunch, AccountLaunches, AccountLease, AccountProcessRecords, AccountSignIn,
    AccountSignOut, AccountStoreFailed, AccountView, AddAccount, AddedRequest, AdmissionParts,
    AgentAccountStore, AgentAccounts, AgentPrograms, ChangedBy, DefaultSet, FolderEntry,
    FolderFailed, GroupEnd, IdleHarnesses, Inserted, KeyFailed, KeyRequest, KeySet, LogoutOutcome,
    MarkedRemoving, NewProcessRecord, NoAccountKeys, NoAccountLaunches, NoAccountSignOut,
    NoAgentPrograms, NoIdleHarnesses, ProcessGroups, ProcessRecord, ProgramUnknown, Renamed,
    SetKey, SignInCommand, SignInProvider, SignOutCommand, SignOutFailed,
    ACCOUNT_STORE_UNAVAILABLE, ACCOUNT_UNAVAILABLE, DEFAULT_LABEL, MAX_KEY_BYTES, MAX_OWN_ACCOUNTS,
    REMOVAL_RECHECK,
};
mod enablement;
pub use enablement::{
    AgentEnabler, CommandInitiator, EnablementAttempt, EnablementAudit, EnablementAuditFailed,
    EnablementCommand, EnablementCommands, EnablementOutcome, EnablementRefusal, EnablementState,
    EnablerRefusal, MAX_ATTEMPTS,
};
mod gateway_catalog;
pub use gateway_catalog::{CatalogWire, GatewayCatalog};
mod host_environment;
pub use host_environment::{
    launch_search_path, settled, Capture, CaptureFailure, CaptureGeneration, CaptureState,
    CapturedEnvironment, HostEnvironment, ShellEnvironment, UncapturedEnvironment,
};
mod login_shell;
pub use login_shell::{CaptureCancel, CaptureRequest, LoginShell, ShellError, ShellReport};
mod host_runtimes;
pub use host_runtimes::{
    AdmittedRuntime, CandidateFacts, CandidateRefusal, FileIdentity, HostRuntimes,
    RuntimeCommandRefusal, SharedHostRuntimes, UnresolvedHostRuntimes,
};
mod reported_version;
pub use reported_version::{BandVersion, VerifiedVersion};
mod local_host_runtimes;
pub use local_host_runtimes::{
    search_path, settled_status, HostRuntimeParts, HostRuntimeSettings, Inspection,
    LocalHostRuntimes, NoRuntimeNotes, NoRuntimePins, RuntimeNotes, RuntimePins, RuntimeProbe,
    VersionAnswer,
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
mod readiness_cache;
mod sign_in_evidence;
mod standard_sign_ins;
pub use readiness_cache::{AgentReadinessCache, ReadingFailure, READINESS_DEADLINE};
pub use sign_in_evidence::{RefusedSignIns, SignInEvidenceStore, SignInObserver};
pub use standard_sign_ins::{
    RecheckFollower, StandardAgentSessions, StandardLaunch, StandardLaunchFuture,
    StandardReadiness, StandardSessionFuture, StandardSignIn, StandardSignIns,
};
