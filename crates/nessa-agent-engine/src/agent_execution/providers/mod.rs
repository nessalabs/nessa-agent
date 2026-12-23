//! Provider adapters implement execution behind the public Agent entry point.
//!
//! ```text
//! Agent -> AgentProvider -> OpenedProviderSession
//!                           |-> ProviderSession -> ProviderSessionBackend
//!                           |-> ExecutionEventStream
//! WorkPermit -> NativeExecutionHandoff -> serialized native dispatch (after preparation)
//! active ExecutionId -> steer -> Injected / PromptRequired
//! ModelChange::between -> validated factory target (or ModelChangeRefusal) -> ModelChangeEffect
//!                         -> durable ModelChangeRecord / current configuration
//!                         -> ProviderOperationFailure (stage + ModelChangeCause + session state)
//! WorkPermit generation -> ModelChange dispatch -> matching pre-send refusal or uncertain failure
//! SessionCloseRequest -> backend close -> CleanupReport (resources + audit)
//! failed open -> ProviderOpenError -> ProviderCleanup (when resources remain)
//! executable snapshot -> per-generation use guard -> release after confirmed cleanup
//! finalized adapter facts -> validated recipe -> ExecutionReport -> storage
//! ```
//! Arrows show calls and returned handles. These ports describe a complete
//! invocation runtime; ACP need not expose individual model/tool steps.
//! ProviderIdentity validates and compacts exact resume components before any
//! adapter can return them; snapshot decoding uses the same constructor.
//! Shutdown requests preserve the initiating cause; returned outcomes separately
//! describe whether resource cleanup was confirmed. Operation failures carry explicit
//! provider session status; execution reports distinguish rejection from observed settlement.
//! Diagnostic errors never determine admission or resource ownership.
//! ProviderSession passes validated file preparation as ProviderInputFuture.
//! The backend polls it under its operation deadline before native handoff;
//! preparation, image reads and dispatch share that deadline.
//! ProviderOperationCapabilities flows from the live backend into ProviderSession,
//! which resolves the private effective OperationCapabilities read by Agent;
//! model capabilities are owned snapshots of the acknowledged current configuration.
//! ApprovalModeChoice is binding-owned catalog data. A live preset change goes
//! through ProviderSessionBackend and is acknowledged only after that binding
//! verifies the effective provider configuration; an uncertain generation is
//! cleaned up before another one is attached.
//! Admission reads one negotiated fact from it: an image message is refused when
//! the agent is known not to take images, and admitted while that is not yet known.
//! A backend's `validate_input` adds what it could never deliver, such as a
//! message too large for one frame. Every refusal of a message's images is an
//! ImageInputRefusal, the same value at admission and at dispatch.
//! UserImageSource is how an adapter turns a message's image references into
//! bytes just before dispatch, off the task that owns the provider connection;
//! requests, queues, and snapshots only ever hold references.
//! ProviderSessionDeleter is how one agent's binding deletes that agent's own
//! record of a session nothing runs any more, over a connection of its own
//! that never resumes the session; each binding says what a successful delete
//! means for its agent (ProviderSessionDeletion).
//! HarnessHost is where a binding starts its harness when that is another
//! machine: the binding stays here and speaks its agent protocol over the
//! harness's standard streams, which the host carries (`AgentProvider::on_host`).
//! HarnessHostIdentity borrows that captured owner for live factory comparisons;
//! saved configuration fingerprints do not contain this process-local authority.

mod approval;
mod close;
#[cfg(any(test, feature = "test-support"))]
pub mod contract_tests;
mod deletion;
mod executable_use;
mod finalized_execution;
mod harness_host;
mod identity;
mod images;
mod input_files;
mod native_hooks;
mod open;
mod open_credentials;
mod operations;
mod ports;
mod process_admission;
mod program;
mod reports;
mod session;
#[cfg(any(test, feature = "test-support"))]
pub mod stand_in;
mod steering;
pub use approval::{ApprovalMode, ApprovalModeChoice};
pub use close::SessionCloseRequest;
pub use deletion::{
    BothContexts, ProviderSessionDeleter, ProviderSessionDeletion, ProviderSessionDeletionFuture,
};
pub use executable_use::{
    ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseAdmissionOwner, ExecutableUseError,
    ExecutableUseGuard, ExecutableUseSnapshot, ReportedVersion, VersionFit,
};
#[doc(hidden)]
pub use finalized_execution::{
    FinalizedExecutionProjection, FinalizedExecutionSource, FinalizedFailureComponent,
};
#[doc(hidden)]
pub use harness_host::relay_of;
pub use harness_host::{
    HarnessCleanupFuture, HarnessControl, HarnessHost, HarnessHostIdentity, HarnessLaunch,
    HarnessMcpRelay, HarnessProcess, HereLaunch,
};
pub use identity::ProviderIdentity;
pub use images::{ImageInputRefusal, UserImageError, UserImageFuture, UserImageSource};
pub use input_files::{
    InputFileFuture, InputFileResolver, PreparedInputFile, ProviderInputFuture, UserFileError,
};
pub use native_hooks::NativeHooksSwitch;
#[doc(hidden)]
pub use open::{FailedOpenCauseSource, FailedOpenCleanup};
pub use open::{
    ProviderCleanup, ProviderOpenControl, ProviderOpenError, ProviderOpenFuture,
    ProviderOpenRequest,
};
pub use open_credentials::{OpenCredentialSource, OpenCredentials};
pub use operations::{
    CompactionReportingCapability, ElicitationForwardingCapability, IncomingElicitationCapability,
    ModelSwitchReportingCapability, NativeHookSuppressionCapability, OperationCapabilities,
    PermissionDeferralCapability, PermissionDenialCapability, PolicyCloseSessionCapability,
    PolicyEndTurnCapability, PreToolPolicyCapability, ProviderCompactionReportingCapability,
    ProviderModelSwitchReportingCapability, ProviderOperationCapabilities,
    ProviderPermissionDeferralCapability, SessionCloseOwnership, TurnStopCleanup,
};
pub use ports::{
    AgentProvider, CloseOutcome, ExecutionEventStream, NativeExecutionHandoff,
    OpenedProviderSession, ProviderSessionBackend,
};
pub use process_admission::ProcessAdmission;
pub use program::{AgentProgram, BoundProgram, CredentialEnvironment};
pub use reports::{
    CleanupFuture, CleanupReport, ExecutionReport, ExecutionReportSource, ObservationFailure,
    ObservationFailureCause, PromptUsage, ProviderExecutionFuture, ProviderExecutionReply,
    ProviderObservationFuture, ProviderOperationFailure, ProviderOperationFuture,
    ProviderOperationResult, ProviderOperationStage, ProviderSessionState, ResourceCleanup,
};
pub(crate) use session::validate_configured_input;
pub use session::ProviderSession;
#[cfg(feature = "test-support")]
pub use session::ProviderSessionControls;

pub use steering::SteeringOutcome;

mod model_change;
pub use model_change::{
    ModelChange, ModelChangeCause, ModelChangeEffect, ModelChangeRecord, ModelChangeRefusal,
    ModelChangeTiming, ModelConfiguration, SessionConfigurationKind, SessionConfigurationRecord,
};
