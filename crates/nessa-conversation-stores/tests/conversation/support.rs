//! Test-only provider and metadata ports; all scheduling runs through the real SDK Agent.
use crate::application::{
    AccessAsk, AccessDecision, AccessDenial, AttachmentRelease, CatalogueEntryAccess,
    ConversationAccessPolicyEvaluator, ConversationAgent, ConversationAgentFuture,
    ConversationAgentSource, ConversationAgents, ConversationAttachments, ConversationCreation,
    ConversationCreationAudit, ConversationCreationAuditRecord, ConversationCreationDisposition,
    ConversationDeletionAudit, ConversationDeletionAuditRecord, ConversationDeletionBudgets,
    ConversationDependencies, ConversationError, ConversationFileLinkAudit,
    ConversationFileLinkAuditRecord, ConversationFuture, ConversationLimits, ConversationListing,
    ConversationModeApplication, ConversationModeRequest, ConversationModeRequestState,
    ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState,
    ConversationRepository, ConversationService, ConversationSummaries, ListedConversation,
    ListedConversations, ObservationCursor, ObservedConversations, ProviderSessionEraser,
    ProviderSessionErasers, Reader, ReviewNoticeAudit, ReviewNoticeAuditFailure,
    ReviewNoticeAuditRecord, UnfinishedDeletions,
};
use crate::application::{
    AnswerAttempt, ConversationAgentSwitch, SelectionRecord, SettledChoice, SwitchAuditPhase,
};
use crate::domain::{Conversation, ConversationDeletion, ProviderSessionErasure};
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageChunk};
use nessa_agent_domain::agent_execution::permissions::{
    PermissionAuthority, PermissionAuthorityError, PermissionDecision, PermissionEffect,
    PermissionId, PermissionOfferPolicy, PermissionOption, PermissionOptionId, PermissionOptions,
    PermissionScope,
};
use nessa_agent_domain::agent_execution::prompts::{ImageReference, UserMessage};
use nessa_agent_domain::agent_execution::questions::{AgentQuestion, QuestionId};
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_domain::agent_execution::tools::{ToolCallId, ToolCallUpdate};
use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, Modalities, ModelFeatures};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::{
    ExecutionAudit, ExecutionAuditRecord, ExecutionController, ExecutionEvent, ExecutionUpdate,
    PermissionAuthoritySource,
};
use nessa_agent_ports::agent_execution::permissions::{
    PermissionAnswer, PermissionCancellation, PermissionCancellationRequest, PermissionResolution,
    PermissionSelectionState, QuestionAnswer,
};
use nessa_agent_ports::agent_execution::providers::{
    AgentProvider, ApprovalMode, CleanupFuture, CleanupReport, CloseOutcome, ExecutionEventStream,
    ExecutionReport, ModelChange, ModelChangeEffect, ModelChangeTiming, ObservationFailure,
    OpenedProviderSession, ProviderExecutionFuture, ProviderExecutionReply, ProviderIdentity,
    ProviderInputFuture, ProviderObservationFuture, ProviderOpenError, ProviderOpenFuture,
    ProviderOpenRequest, ProviderOperationCapabilities, ProviderOperationFailure,
    ProviderOperationFuture, ProviderSession, ProviderSessionBackend, ProviderSessionState,
    SessionCloseRequest, SteeringOutcome,
};
use nessa_agent_ports::agent_execution::providers::{HarnessHostIdentity, NativeExecutionHandoff};
use nessa_agent_ports::agent_execution::sessions::SessionStorage;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use nessa_agent_ports::agent_execution::traces::LocalTraceStore;
use nessa_agent_ports::dto::{ImageInputLimitsDto, ModalitiesDto, ModelMetadataDto, ReasoningDto};
use nessa_auth::application::owner_moves::OwnerMoving;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::selection::Cause;
use nessa_conversation_core::ConversationId;
use nessa_product_values::shapes::SessionErrorCode;
pub use nessa_session_store::{InMemoryStorage, RecordStorage};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::domain::ConversationSummary;
use nessa_types::agents::AgentId;
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::{future::Future, pin::Pin};
use tokio::sync::oneshot::Receiver;
use tokio::sync::{mpsc, oneshot, Notify};
use uuid::Uuid;

#[path = "cold_history.rs"]
mod cold_history;
pub use cold_history::ColdHistory;

pub struct AcceptingAudit;
impl ExecutionAudit for AcceptingAudit {
    fn record(
        &self,
        _record: ExecutionAuditRecord,
    ) -> nessa_agent_ports::agent_execution::agents::AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Default)]
pub struct RecordingReviewNoticeAudit {
    pub records: Mutex<Vec<Arc<ReviewNoticeAuditRecord>>>,
}

impl ReviewNoticeAudit for RecordingReviewNoticeAudit {
    fn record(
        &self,
        record: Arc<ReviewNoticeAuditRecord>,
    ) -> Pin<Box<dyn Future<Output = Result<(), ReviewNoticeAuditFailure>> + Send + '_>> {
        self.records.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ModeRecordChange {
    Conversation,
    Organization,
    Request,
    Principal,
    Surface,
    Prior,
    Requested,
    Application,
    Time,
    State,
}
impl ModeRecordChange {
    pub const ALL: [Self; 10] = [
        Self::Conversation,
        Self::Organization,
        Self::Request,
        Self::Principal,
        Self::Surface,
        Self::Prior,
        Self::Requested,
        Self::Application,
        Self::Time,
        Self::State,
    ];
    pub fn changed(self, record: ConversationModeRequest) -> ConversationModeRequest {
        match self {
            Self::Conversation => ConversationModeRequest {
                conversation_id: ConversationId::new(&Uuid::from_u128(2).to_string()).unwrap(),
                ..record
            },
            Self::Organization => ConversationModeRequest {
                organization_id: OrganizationId::new("other-org").unwrap(),
                ..record
            },
            Self::Request => ConversationModeRequest {
                request_id: "other-request".into(),
                ..record
            },
            Self::Principal => ConversationModeRequest {
                initiator_principal_id: PrincipalId::new("other-person").unwrap(),
                ..record
            },
            Self::Surface => ConversationModeRequest {
                initiator_surface_id: "other-surface".into(),
                ..record
            },
            Self::Prior => ConversationModeRequest {
                prior: if record.prior == ConversationApprovalMode::Ask {
                    ConversationApprovalMode::Auto
                } else {
                    ConversationApprovalMode::Ask
                },
                ..record
            },
            Self::Requested => ConversationModeRequest {
                requested: if record.requested == ConversationApprovalMode::Auto {
                    ConversationApprovalMode::Ask
                } else {
                    ConversationApprovalMode::Auto
                },
                ..record
            },
            Self::Application => ConversationModeRequest {
                application: Some(ConversationModeApplication::Deferred),
                ..record
            },
            Self::Time => ConversationModeRequest {
                requested_at_ms: record.requested_at_ms + 1,
                ..record
            },
            Self::State => ConversationModeRequest {
                state: ConversationModeRequestState::NotApplied,
                ..record
            },
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum ModeTerminalFault {
    InvokeBefore,
    PollBefore,
    InvokeAfter,
    PollAfter,
    Record(ModeRecordChange),
}
#[derive(Clone, Copy, Debug)]
pub enum ModeReadbackFault {
    Refuse,
    Absent,
    InvokePanic,
    PollPanic,
    Record(ModeRecordChange),
}

#[derive(Default)]
pub struct MemoryRepository {
    pub records: Mutex<HashMap<ConversationId, Conversation>>,
    /// Conversations whose agent closed its thread (`close_thread`).
    pub closed_threads: Mutex<std::collections::HashSet<ConversationId>>,
    /// What each conversation's agent asked its owner (`ask_owner`).
    /// Taken by `open_thread` after its write, so a test can hold the
    /// opening there; `thread_opened` is told once the write is done.
    pub open_thread_gate: tokio::sync::Mutex<()>,
    pub thread_opened: tokio::sync::Notify,
    /// While set, whether a conversation's mode needs verifying cannot be
    /// read: a submission is refused before the agent sees it.
    pub verification_unreadable: AtomicBool,
    /// While set, that read panics: a submission's own task fails, and
    /// whether the agent has it is not known to its caller.
    pub verification_panics: AtomicBool,
    /// When set, the next such read says it began and waits until the test
    /// lets it go: a submission held under its lock, past its resolve.
    pub verification_gate: Mutex<Option<(Arc<Notify>, Receiver<()>)>>,
    /// The same, for the read of a pending mode change: a submission held
    /// under its lock, before its resolve.
    pub pending_gate: Mutex<Option<(Arc<Notify>, Receiver<()>)>>,
    pub model_requests: Mutex<HashMap<(ConversationId, String), ConversationModelRequest>>,
    pub refuse_diagnostic: AtomicBool,
    pub panic_diagnostic: AtomicBool,
    pub diagnostic_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    pub agent_switches:
        Mutex<HashMap<(ConversationId, String), crate::application::ConversationAgentSwitch>>,
    pub mode_requests: Mutex<HashMap<(ConversationId, String), ConversationModeRequest>>,
    pub lose_mode_intent_ack: AtomicBool,
    pub lose_mode_commit_ack: AtomicBool,
    pub mode_terminal_fault: Mutex<Option<ModeTerminalFault>>,
    pub mode_intent_change: Mutex<Option<ModeRecordChange>>,
    pub mode_application_change: Mutex<Option<ModeRecordChange>>,
    pub mode_lookup_reply: Mutex<Option<ConversationModeRequest>>,
    pub mode_loaded_reply: Mutex<Option<Conversation>>,
    /// Fail one metadata read without changing the stored conversation.
    pub metadata_load_failure: Mutex<Option<ConversationError>>,
    /// Pauses a metadata reply after reading it, before its caller's policy admission.
    pub metadata_load_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    /// Pauses one create after it stores the row, before it answers.
    pub creation_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    /// Override one create acknowledgement after its proposed target is stored.
    pub creation_reply: Mutex<Option<ConversationCreation>>,
    /// A concurrent creator establishes this row after the initial load, before create.
    pub creation_race: Mutex<Option<Conversation>>,
    pub mode_pending_change: Mutex<Option<(ModeRecordChange, bool)>>,
    pub mode_readback_fault: Mutex<Option<ModeReadbackFault>>,
    pub mode_panic_payload_drop: AtomicBool,
    pub mode_terminal_gate: Mutex<Option<(Arc<Notify>, Receiver<()>)>>,
    pub refuse_mode_commit_once: AtomicBool,
    /// Refuse to write a tombstone that says the deletion finished.
    pub refuse_finishing: AtomicBool,
    pub tombstone_answer_lost: AtomicBool,
    /// Refuse to write a tombstone that settles the provider session.
    pub refuse_settling: AtomicBool,
    /// Refuse to keep what a deletion read of its history.
    pub refuse_keeping_the_read: AtomicBool,
    /// Catalogue incarnation captured with each admission snapshot.
    pub catalogue_incarnation: Mutex<String>,
    /// Monotonic row revision. A first tombstone advances it.
    pub change_revisions: Mutex<HashMap<ConversationId, u64>>,
}

pub struct AcceptingModeAudit;
impl crate::application::ConversationModeAudit for AcceptingModeAudit {
    fn record_switch(
        &self,
        _request: ConversationAgentSwitch,
        _phase: SwitchAuditPhase,
        _fallback: Option<Cause>,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn record(
        &self,
        _request: crate::application::ConversationModeRequest,
        _phase: crate::application::ConversationModeAuditPhase,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}
#[derive(Default)]
pub struct RecordingModeAudit {
    pub switches: Mutex<Vec<(ConversationAgentSwitch, SwitchAuditPhase, Option<Cause>)>>,
    pub refuse_switch: AtomicBool,
    pub refuse_switch_phase: Mutex<Option<SwitchAuditPhase>>,
    pub requested_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    pub records: Mutex<
        Vec<(
            ConversationModeRequest,
            crate::application::ConversationModeAuditPhase,
        )>,
    >,
    pub fail_application_once: AtomicBool,
    pub fail_recovery_once: AtomicBool,
    pub refuse_recovery: AtomicBool,
}
impl crate::application::ConversationModeAudit for RecordingModeAudit {
    fn record_switch(
        &self,
        request: ConversationAgentSwitch,
        phase: SwitchAuditPhase,
        fallback: Option<Cause>,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            if phase == SwitchAuditPhase::Requested {
                let gate = self.requested_gate.lock().unwrap().take();
                if let Some((entered, resume)) = gate {
                    entered.send(()).unwrap();
                    resume.await.unwrap();
                }
            }
            if self.refuse_switch.load(Ordering::SeqCst)
                || *self.refuse_switch_phase.lock().unwrap() == Some(phase)
            {
                return Err(ConversationError::Audit);
            }
            self.switches
                .lock()
                .unwrap()
                .push((request, phase, fallback));
            Ok(())
        })
    }
    fn record(
        &self,
        request: ConversationModeRequest,
        phase: crate::application::ConversationModeAuditPhase,
    ) -> ConversationFuture<'_, ()> {
        let fail = match phase {
            crate::application::ConversationModeAuditPhase::Application => {
                self.fail_application_once.swap(false, Ordering::SeqCst)
            }
            crate::application::ConversationModeAuditPhase::RecoveryRestored
            | crate::application::ConversationModeAuditPhase::RecoveryApplied => {
                self.refuse_recovery.load(Ordering::SeqCst)
                    || self.fail_recovery_once.swap(false, Ordering::SeqCst)
            }
        };
        if !fail {
            self.records.lock().unwrap().push((request, phase));
        }
        Box::pin(async move {
            if fail {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}
impl ConversationRepository for MemoryRepository {
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &crate::application::OwnerTransfer,
        _moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        let mut records = self.records.lock().unwrap();
        let moved = match records.get(id) {
            Some(current) if current.owner() == &transfer.from && current.deletion().is_none() => {
                let moved = current.clone().transferred_to(transfer.to.clone());
                records.insert(id.clone(), moved);
                true
            }
            _ => false,
        };
        Box::pin(async move { Ok(moved) })
    }
    fn begin_agent_switch(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        use crate::application::ConversationAgentSwitchState as State;
        let result = (|| {
            let records = self.records.lock().unwrap();
            let current = records
                .get(&request.conversation_id)
                .ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            let mut switches = self.agent_switches.lock().unwrap();
            let key = (request.conversation_id.clone(), request.request_id.clone());
            if let Some(existing) = switches.get(&key) {
                return if existing.same_request(&request) {
                    Ok(existing.clone())
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            let pending = switches.iter().any(|((id, _), switch)| {
                id == &request.conversation_id && switch.state == State::Pending
            });
            if pending
                || request.state != State::Pending
                || current.agent() != Some(request.prior_agent)
                || current.model() != &request.prior_model
                || !request.valid_target()
            {
                return Err(ConversationError::RequestConflict);
            }
            switches.insert(key, request.clone());
            Ok(request)
        })();
        Box::pin(async move { result })
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAgentSwitch>> {
        let pending = self
            .agent_switches
            .lock()
            .unwrap()
            .iter()
            .find(|((conversation, _), switch)| {
                conversation == id
                    && switch.state == crate::application::ConversationAgentSwitchState::Pending
            })
            .map(|(_, switch)| switch.clone());
        Box::pin(async move { Ok(pending) })
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        let key = (id.clone(), request_id.to_owned());
        let models = self.model_requests.lock().unwrap();
        let switches = self.agent_switches.lock().unwrap();
        let result =
            SelectionRecord::resolve(models.get(&key).cloned(), switches.get(&key).cloned());
        Box::pin(async move { result })
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            let mut switches = self.agent_switches.lock().unwrap();
            let key = (bound.conversation_id.clone(), bound.request_id.clone());
            let current = switches.get(&key).ok_or(ConversationError::Metadata)?;
            let target = bound
                .requested_identity
                .clone()
                .ok_or(ConversationError::Metadata)?;
            if current.bind_target(target)? != bound {
                return Err(ConversationError::RequestConflict);
            }
            switches.insert(key, bound);
            Ok(())
        })
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        let request_id = request_id.to_owned();
        Box::pin(async move {
            assert!(
                !self.panic_diagnostic.load(Ordering::SeqCst),
                "diagnostic write panicked"
            );
            if self.refuse_diagnostic.load(Ordering::SeqCst) {
                return Err(ConversationError::Metadata);
            }
            let gate = self.diagnostic_gate.lock().unwrap().take();
            if let Some((entered, release)) = gate {
                let _ = entered.send(());
                let _ = release.await;
            }
            let mut switches = self.agent_switches.lock().unwrap();
            let saved = switches
                .get_mut(&(id, request_id))
                .ok_or(ConversationError::Metadata)?;
            if saved.state == crate::application::ConversationAgentSwitchState::Pending {
                saved.failure_code = Some(code);
            }
            Ok(())
        })
    }
    fn hand_off_model_request(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        Box::pin(async move {
            let key = (request.conversation_id.clone(), request.request_id.clone());
            let mut models = self.model_requests.lock().unwrap();
            let mut switches = self.agent_switches.lock().unwrap();
            let model = models.get_mut(&key).ok_or(ConversationError::Metadata)?;
            if !request.agrees_with(model) {
                return Err(ConversationError::RequestConflict);
            }
            if model.state == ConversationModelRequestState::HandedOff {
                return switches
                    .get(&key)
                    .cloned()
                    .ok_or(ConversationError::Metadata);
            }
            if model.state != ConversationModelRequestState::Pending || switches.contains_key(&key)
            {
                return Err(ConversationError::RequestConflict);
            }
            model.state = ConversationModelRequestState::HandedOff;
            switches.insert(key, request.clone());
            Ok(request)
        })
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        use crate::application::ConversationAgentSwitchState as State;
        let result = (|| {
            if state == State::Pending {
                return Err(ConversationError::InvalidInput);
            }
            let mut records = self.records.lock().unwrap();
            let mut switches = self.agent_switches.lock().unwrap();
            let key = (id.clone(), request_id.to_owned());
            let request = switches
                .get(&key)
                .ok_or(ConversationError::NotFound)?
                .clone();
            if request.state != State::Pending {
                return if request.state == state {
                    Ok(request)
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            if state == State::Applied {
                let current = records.get(id).ok_or(ConversationError::NotFound)?;
                let switched = current
                    .clone()
                    .with_agent_selection(request.requested_agent, request.requested_model.clone())
                    .with_approval_mode(request.target_mode);
                records.insert(id.clone(), switched);
            }
            let settled = crate::application::ConversationAgentSwitch {
                state,
                failure_code: if state == State::Applied {
                    None
                } else {
                    request.failure_code
                },
                ..request
            };
            switches.insert(key, settled.clone());
            Ok(settled)
        })();
        Box::pin(async move { result })
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        let result = (|| {
            let records = self.records.lock().unwrap();
            let current = records
                .get(&request.conversation_id)
                .ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            let mut requests = self.model_requests.lock().unwrap();
            let key = (request.conversation_id.clone(), request.request_id.clone());
            if let Some(existing) = requests.get(&key) {
                return if existing.organization_id == request.organization_id
                    && existing.initiator_principal_id == request.initiator_principal_id
                    && existing.initiator_surface_id == request.initiator_surface_id
                    && existing.requested_model == request.requested_model
                {
                    Ok(existing.clone())
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            if current.model() != &request.prior_model
                || current.approval_mode() != request.prior_approval_mode
                || current.organization() != &request.organization_id
                || requests.values().any(|r| {
                    r.conversation_id == request.conversation_id
                        && r.state == ConversationModelRequestState::Pending
                })
                || self.mode_requests.lock().unwrap().values().any(|r| {
                    r.conversation_id == request.conversation_id
                        && r.state == ConversationModeRequestState::Pending
                })
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            requests.insert(key, request.clone());
            Ok(request)
        })();
        Box::pin(async move { result })
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        let found = self
            .model_requests
            .lock()
            .unwrap()
            .values()
            .find(|r| &r.conversation_id == id && r.state == ConversationModelRequestState::Pending)
            .cloned();
        Box::pin(async move { Ok(found) })
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        let result = (|| {
            let mut requests = self.model_requests.lock().unwrap();
            let key = (id.clone(), request_id.to_owned());
            let request = requests.get(&key).ok_or(ConversationError::NotFound)?;
            if request.state != ConversationModelRequestState::Pending {
                return Err(ConversationError::RequestConflict);
            }
            if matches!(&application,ConversationModelApplication::Applied(s) if s.model!=request.requested_model)
            {
                return Err(ConversationError::RequestConflict);
            }
            let request = request.observed(application)?;
            requests.insert(key, request.clone());
            Ok(request)
        })();
        Box::pin(async move { result })
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        let result = (|| {
            if state == ConversationModelRequestState::Pending {
                return Err(ConversationError::InvalidInput);
            }
            let mut records = self.records.lock().unwrap();
            let mut requests = self.model_requests.lock().unwrap();
            let key = (id.clone(), request_id.to_owned());
            let request = requests.get(&key).ok_or(ConversationError::NotFound)?;
            if request.state != ConversationModelRequestState::Pending {
                return if request.state == state {
                    Ok(request.clone())
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            let current = records.get(id).ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            if state == ConversationModelRequestState::NotApplied
                && !matches!(
                    request.application,
                    Some(ConversationModelApplication::Refused(_))
                )
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            if current.model() != &request.prior_model
                || current.approval_mode() != request.prior_approval_mode
                || request.application.is_none()
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            if state == ConversationModelRequestState::Applied {
                let Some(ConversationModelApplication::Applied(selection)) = &request.application
                else {
                    return Err(ConversationError::ModelChangeUncertain);
                };
                let selected = current
                    .clone()
                    .with_model_selection(selection.model.clone(), selection.approval_mode);
                records.insert(id.clone(), selected);
            }
            let request = ConversationModelRequest {
                state,
                terminal_failure_code,
                ..request.clone()
            };
            requests.insert(key, request.clone());
            Ok(request)
        })();
        Box::pin(async move { result })
    }

    fn begin_mode_change(
        &self,
        request: ConversationModeRequest,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        let records = self.records.lock().unwrap();
        let mut requests = self.mode_requests.lock().unwrap();
        let result = (|| {
            let current = records
                .get(&request.conversation_id)
                .ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            if self.model_requests.lock().unwrap().values().any(|other| {
                other.conversation_id == request.conversation_id
                    && other.state == ConversationModelRequestState::Pending
            }) {
                return Err(ConversationError::ModelChangeUncertain);
            }
            let key = (request.conversation_id.clone(), request.request_id.clone());
            if let Some(existing) = requests.get(&key) {
                if existing.initiator_principal_id != request.initiator_principal_id
                    || existing.organization_id != request.organization_id
                    || existing.initiator_surface_id != request.initiator_surface_id
                    || existing.requested != request.requested
                {
                    return Err(ConversationError::RequestConflict);
                }
                return Ok(existing.clone());
            }
            if requests.values().any(|other| {
                other.conversation_id == request.conversation_id
                    && other.state == ConversationModeRequestState::Pending
            }) || current.approval_mode() != request.prior
                || current.organization() != &request.organization_id
            {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            requests.insert(key, request.clone());
            if self.lose_mode_intent_ack.swap(false, Ordering::SeqCst) {
                Err(ConversationError::Metadata)
            } else {
                Ok(request)
            }
        })();
        let change = self.mode_intent_change.lock().unwrap().take();
        Box::pin(async move {
            result.map(|record| change.map_or(record.clone(), |change| change.changed(record)))
        })
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>> {
        let found = self
            .mode_requests
            .lock()
            .unwrap()
            .values()
            .find(|request| {
                &request.conversation_id == id
                    && request.state == ConversationModeRequestState::Pending
            })
            .cloned();
        let change = {
            let mut next = self.mode_pending_change.lock().unwrap();
            let change = next.as_ref().map(|(change, _)| *change);
            if next.as_ref().is_some_and(|(_, persistent)| !persistent) {
                next.take();
            }
            change
        };
        let found =
            found.map(|record| change.map_or(record.clone(), |change| change.changed(record)));
        let gate = self.pending_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((began, open)) = gate {
                began.notify_one();
                let _ = open.await;
            }
            Ok(found)
        })
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>> {
        let found = self
            .mode_requests
            .lock()
            .unwrap()
            .get(&(id.clone(), request_id.to_owned()))
            .cloned();
        let found = self.mode_lookup_reply.lock().unwrap().take().or(found);
        let fault = if found
            .as_ref()
            .is_some_and(|request| request.application.is_some())
        {
            self.mode_readback_fault.lock().unwrap().take()
        } else {
            None
        };
        let payload_drop = self.mode_panic_payload_drop.load(Ordering::SeqCst);
        if matches!(fault, Some(ModeReadbackFault::InvokePanic)) {
            mode_panic(payload_drop, "mode readback invocation fault")
        }
        Box::pin(async move {
            match fault {
                Some(ModeReadbackFault::Refuse) => Err(ConversationError::Metadata),
                Some(ModeReadbackFault::Absent) => Ok(None),
                Some(ModeReadbackFault::PollPanic) => {
                    mode_panic(payload_drop, "mode readback polling fault")
                }
                Some(ModeReadbackFault::Record(change)) => {
                    Ok(found.map(|record| change.changed(record)))
                }
                _ => Ok(found),
            }
        })
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        let id = id.clone();
        Box::pin(async move {
            let mut records = self.records.lock().unwrap();
            let record = records.get_mut(&id).ok_or(ConversationError::NotFound)?;
            *record = record
                .clone()
                .with_agent_selection(choice.agent, choice.model)
                .with_approval_mode(choice.approval_mode);
            Ok(record.clone())
        })
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.closed_threads.lock().unwrap().insert(id.clone());
        Box::pin(async { Ok(()) })
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.closed_threads.lock().unwrap().remove(id);
        self.thread_opened.notify_one();
        Box::pin(async move {
            drop(self.open_thread_gate.lock().await);
            Ok(())
        })
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        let closed = self.closed_threads.lock().unwrap().contains(id);
        Box::pin(async move { Ok(closed) })
    }
    fn owned(
        &self,
        owner: &nessa_auth::domain::Owner,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let mut owned: Vec<_> = self
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.deletion().is_none() && record.allows(owner))
            .map(|record| record.id().clone())
            .collect();
        owned.sort_by_key(ToString::to_string);
        Box::pin(async move { Ok(owned) })
    }
    fn of_app(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        app: &nessa_auth::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let mut made: Vec<_> = self
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| {
                record.deletion().is_none()
                    && record.owner().organization() == organization
                    && of_app(record, app)
            })
            .map(|record| record.id().clone())
            .collect();
        made.sort_by_key(ToString::to_string);
        Box::pin(async move { Ok(made) })
    }
    fn work_of_app(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        app: &nessa_auth::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let mut made: Vec<_> = self
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| {
                record.deletion().is_none()
                    && record.owner().organization() == organization
                    && of_app(record, app)
                    && !record
                        .creation()
                        .surface()
                        .starts_with(crate::application::WORKFLOW_SURFACE_PREFIX)
            })
            .map(|record| record.id().clone())
            .collect();
        made.sort_by_key(ToString::to_string);
        Box::pin(async move { Ok(made) })
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        if self.verification_unreadable.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        assert!(
            !self.verification_panics.load(Ordering::SeqCst),
            "the conversation's record cannot be read"
        );
        let found = self.mode_requests.lock().unwrap().values().any(|request| {
            &request.conversation_id == id
                && request.state == ConversationModeRequestState::Applied
                && request.application == Some(ConversationModeApplication::Deferred)
        });
        let gate = self.verification_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((began, open)) = gate {
                began.notify_one();
                let _ = open.await;
            }
            Ok(found)
        })
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModeApplication,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        let mut requests = self.mode_requests.lock().unwrap();
        let result = (|| {
            let request = requests
                .get_mut(&(id.clone(), request_id.to_owned()))
                .ok_or(ConversationError::NotFound)?;
            if request.state != ConversationModeRequestState::Pending
                || request.application.is_some_and(|existing| {
                    existing != application
                        && !(existing == ConversationModeApplication::Uncertain
                            && application == ConversationModeApplication::Applied)
                })
            {
                return Err(ConversationError::RequestConflict);
            }
            request.application = Some(application);
            Ok(request.clone())
        })();
        let change = self.mode_application_change.lock().unwrap().take();
        Box::pin(async move {
            result.map(|record| change.map_or(record.clone(), |change| change.changed(record)))
        })
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModeRequestState,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        let fault = if state == ConversationModeRequestState::Applied {
            self.mode_terminal_fault.lock().unwrap().take()
        } else {
            None
        };
        if matches!(fault, Some(ModeTerminalFault::InvokeBefore)) {
            panic!("mode commit invocation fault before write")
        }
        if matches!(fault, Some(ModeTerminalFault::PollBefore)) {
            return Box::pin(async { panic!("mode commit polling fault before write") });
        }
        let mut records = self.records.lock().unwrap();
        let mut requests = self.mode_requests.lock().unwrap();
        let result = (|| {
            if state == ConversationModeRequestState::Pending {
                return Err(ConversationError::InvalidInput);
            }
            let request = requests
                .get_mut(&(id.clone(), request_id.to_owned()))
                .ok_or(ConversationError::NotFound)?;
            if request.application.is_none()
                || (state == ConversationModeRequestState::Applied
                    && !matches!(
                        request.application,
                        Some(
                            ConversationModeApplication::Applied
                                | ConversationModeApplication::Deferred
                        )
                    ))
            {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if request.state != ConversationModeRequestState::Pending {
                return if request.state == state {
                    Ok(request.clone())
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            let current = records
                .get(id)
                .cloned()
                .ok_or(ConversationError::NotFound)?;
            if current.approval_mode() != request.prior {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if self.refuse_mode_commit_once.swap(false, Ordering::SeqCst) {
                return Err(ConversationError::Metadata);
            }
            if state == ConversationModeRequestState::Applied {
                records.insert(id.clone(), current.with_approval_mode(request.requested));
            }
            request.state = state;
            if self.lose_mode_commit_ack.swap(false, Ordering::SeqCst) {
                Err(ConversationError::Metadata)
            } else {
                Ok(request.clone())
            }
        })();
        drop(requests);
        drop(records);
        let payload_drop = self.mode_panic_payload_drop.load(Ordering::SeqCst);
        if matches!(fault, Some(ModeTerminalFault::InvokeAfter)) {
            mode_panic(payload_drop, "mode commit invocation fault after write")
        }
        let gate = self.mode_terminal_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((began, open)) = gate {
                began.notify_one();
                let _ = open.await;
            }
            match fault {
                Some(ModeTerminalFault::PollAfter) => {
                    mode_panic(payload_drop, "mode commit polling fault after write")
                }
                Some(ModeTerminalFault::Record(change)) => {
                    result.map(|record| change.changed(record))
                }
                _ => result,
            }
        })
    }
    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        let snapshot = self.load_admission_snapshot(id);
        Box::pin(async move {
            snapshot
                .await
                .map(|found| found.map(|snapshot| snapshot.into_conversation()))
        })
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAdmissionSnapshot>> {
        use crate::application::{ConversationAdmissionSnapshot, ConversationAdmissionToken};
        // Row and revision under one lock, in the same order as
        // `record_deletion`, so a tombstone cannot change only one of them.
        let (stored, incarnation, change_revision) = {
            let records = self.records.lock().unwrap();
            let stored = records.get(id).cloned();
            let incarnation = self.catalogue_incarnation.lock().unwrap().clone();
            let change_revision = self
                .change_revisions
                .lock()
                .unwrap()
                .get(id)
                .copied()
                .unwrap_or(0);
            (stored, incarnation, change_revision)
        };
        let value = self.mode_loaded_reply.lock().unwrap().take().or(stored);
        let id = id.clone();
        let value = match self.metadata_load_failure.lock().unwrap().take() {
            Some(error) => Err(error),
            None => Ok(value.map(|conversation| {
                ConversationAdmissionSnapshot::new(
                    conversation,
                    ConversationAdmissionToken::new(incarnation, id, change_revision),
                    Some(NonZeroU64::MIN),
                )
            })),
        };
        let gate = self.metadata_load_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((entered, release)) = gate {
                let _ = entered.send(());
                let _ = release.await;
            }
            value
        })
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        let mut conversations: Vec<ConversationId> = self
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.deletion().is_some_and(|deletion| !deletion.erased()))
            .map(|record| record.id().clone())
            .collect();
        conversations.sort_by_key(ToString::to_string);
        Box::pin(async move {
            Ok(UnfinishedDeletions {
                conversations,
                unreadable: 0,
            })
        })
    }
    fn create(&self, value: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        let mut records = self.records.lock().unwrap();
        if let Some(raced) = self.creation_race.lock().unwrap().take() {
            records.insert(raced.id().clone(), raced);
        }
        let (conversation, disposition) = match records.entry(value.id().clone()) {
            std::collections::hash_map::Entry::Occupied(entry) => (
                entry.get().clone(),
                ConversationCreationDisposition::Existing,
            ),
            std::collections::hash_map::Entry::Vacant(entry) => (
                entry.insert(value).clone(),
                ConversationCreationDisposition::Created,
            ),
        };
        let reply = self
            .creation_reply
            .lock()
            .unwrap()
            .take()
            .unwrap_or(ConversationCreation {
                conversation,
                disposition,
            });
        let gate = self.creation_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((entered, release)) = gate {
                let _ = entered.send(());
                let _ = release.await;
            }
            Ok(reply)
        })
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        let mut records = self.records.lock().unwrap();
        let result = match records.get(id).cloned() {
            None => Err(ConversationError::NotFound),
            Some(stored)
                if self.refuse_keeping_the_read.load(Ordering::SeqCst)
                    && stored.deletion().is_some_and(|stored| {
                        stored.provider_session() == &crate::domain::ProviderSessionLink::Unread
                    })
                    && deletion.provider_session()
                        != &crate::domain::ProviderSessionLink::Unread =>
            {
                Err(ConversationError::Metadata)
            }
            Some(_) if deletion.erased() && self.refuse_finishing.load(Ordering::SeqCst) => {
                Err(ConversationError::Metadata)
            }
            Some(_)
                if !deletion.erased()
                    && deletion.provider_erasure().is_some()
                    && self.refuse_settling.load(Ordering::SeqCst) =>
            {
                Err(ConversationError::Metadata)
            }
            // Only persists what the domain says the deletion becomes.
            Some(conversation) => {
                let first_tombstone = conversation.deletion().is_none();
                conversation
                    .deleted(deletion)
                    .map_err(|_| ConversationError::Metadata)
                    .inspect(|deleted| {
                        records.insert(id.clone(), deleted.clone());
                        if first_tombstone {
                            let mut revisions = self.change_revisions.lock().unwrap();
                            let next = revisions.get(id).copied().unwrap_or(0).saturating_add(1);
                            revisions.insert(id.clone(), next);
                        }
                    })
            }
        };
        let result = if self.tombstone_answer_lost.load(Ordering::SeqCst) {
            Err(ConversationError::Metadata)
        } else {
            result
        };
        Box::pin(async move { result })
    }
}

/// Lists what a [`MemoryRepository`] and [`MemorySummaries`] hold, as
/// [`ConversationListing`] promises. A substitute for tests about something
/// else; what the promise means is tested against the store that keeps it
/// (`store.rs`, `listing.rs`). Summaries are read through
/// [`MemorySummaries`], so its failures and gate apply here too: one that
/// cannot be read is counted — under either archived flag, and past the
/// limit too, where the store counts only rows it meets. A service wired to
/// this is judged on its own behaviour, never on what `complete` says.
pub struct MemoryListing {
    pub repository: Arc<MemoryRepository>,
    pub summaries: Arc<MemorySummaries>,
}
fn of_app(record: &Conversation, app: &PrincipalId) -> bool {
    record.made_for() == Some(app)
}

impl ConversationListing for MemoryListing {
    fn changes(
        &self,
        catalogue: &crate::application::Catalogue,
        archived: bool,
        since: u64,
        after: Option<crate::application::ChangeCursor>,
        limit: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, crate::application::ChangedConversations> {
        let revisions = self.repository.change_revisions.lock().unwrap().clone();
        let until = after.as_ref().map_or_else(
            || revisions.values().copied().max().unwrap_or(0),
            |cursor| cursor.until,
        );
        let mut records: Vec<(u64, Conversation)> = self
            .repository
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.allows(&catalogue.owner))
            .filter(|record| {
                let app = catalogue.only_of_app.as_ref();
                app.is_none_or(|app| of_app(record, app))
            })
            .map(|record| {
                (
                    revisions.get(record.id()).copied().unwrap_or(0),
                    record.clone(),
                )
            })
            .filter(|(revision, record)| match &after {
                Some(cursor) => {
                    (*revision, record.id().to_string()) > (cursor.revision, cursor.id.to_string())
                }
                None => *revision > since,
            })
            .filter(|(revision, _)| *revision <= until)
            .collect();
        records.sort_by_key(|(revision, record)| (*revision, record.id().to_string()));
        Box::pin(async move {
            let mut changed = crate::application::ChangedConversations {
                head: crate::application::CatalogueHead {
                    incarnation: "memory".to_owned(),
                    revision: until,
                },
                rows: Vec::new(),
                unreadable: 0,
                next: None,
            };
            let mut last = None;
            for (seen, (revision, conversation)) in records.into_iter().enumerate() {
                let cursor = crate::application::ChangeCursor {
                    revision,
                    id: conversation.id().clone(),
                    until,
                };
                if seen == limit {
                    changed.next = last;
                    break;
                }
                last = Some(cursor.clone());
                let row = if conversation.deletion().is_some() {
                    crate::application::Changed::Removed(conversation.id().clone())
                } else {
                    match self.summaries.load(conversation.id()).await {
                        Ok(Some(summary)) if summary.archived() == archived => {
                            crate::application::Changed::Listed(Box::new(ListedConversation {
                                held: None,
                                conversation,
                                summary,
                            }))
                        }
                        Ok(_) => crate::application::Changed::Removed(conversation.id().clone()),
                        Err(_) => {
                            changed.unreadable += 1;
                            continue;
                        }
                    }
                };
                changed.rows.push((cursor, row));
            }
            Ok(changed)
        })
    }
    fn listed(
        &self,
        ids: &[ConversationId],
        archived: bool,
        _: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>> {
        let records: Vec<Conversation> = {
            let held = self.repository.records.lock().unwrap();
            ids.iter()
                .filter_map(|id| held.get(id))
                .filter(|record| record.deletion().is_none())
                .cloned()
                .collect()
        };
        Box::pin(async move {
            let mut listed = Vec::new();
            for conversation in records {
                if let Ok(Some(summary)) = self.summaries.load(conversation.id()).await {
                    if summary.archived() == archived {
                        listed.push(ListedConversation {
                            held: None,
                            conversation,
                            summary,
                        });
                    }
                }
            }
            Ok(listed)
        })
    }
    fn list(
        &self,
        owner: &nessa_auth::domain::Owner,
        archived: bool,
        limit: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ListedConversations> {
        let records: Vec<Conversation> = self
            .repository
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.allows(owner) && record.deletion().is_none())
            .cloned()
            .collect();
        Box::pin(async move {
            let mut listed = ListedConversations::default();
            for conversation in records {
                match self.summaries.load(conversation.id()).await {
                    Ok(Some(summary)) if summary.archived() == archived => {
                        listed.conversations.push(ListedConversation {
                            held: None,
                            conversation,
                            summary,
                        });
                    }
                    Ok(_) => {}
                    Err(_) => listed.unreadable += 1,
                }
            }
            listed.conversations.sort_by(|left, right| {
                right
                    .summary
                    .updated_at_ms()
                    .cmp(&left.summary.updated_at_ms())
                    .then_with(|| {
                        left.conversation
                            .id()
                            .to_string()
                            .cmp(&right.conversation.id().to_string())
                    })
            });
            listed.conversations.truncate(limit);
            Ok(listed)
        })
    }
    fn owners_of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        let mut owners = Vec::new();
        for record in self.repository.records.lock().unwrap().values() {
            let theirs = record.owner().organization() == organization && of_app(record, app);
            if theirs && record.deletion().is_none() && !owners.contains(record.owner()) {
                owners.push(record.owner().clone());
            }
        }
        Box::pin(async move { Ok(owners) })
    }
    fn owners(&self) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        let mut owners = Vec::new();
        for record in self.repository.records.lock().unwrap().values() {
            if record.deletion().is_some() {
                continue;
            }
            let pair = record.owner().clone();
            if !owners.contains(&pair) {
                owners.push(pair);
            }
        }
        owners.sort();
        Box::pin(async move { Ok(owners) })
    }
    fn observe(
        &self,
        owner: &nessa_auth::domain::Owner,
        archived: bool,
        _: Option<ObservationCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations> {
        let records: Vec<Conversation> = self
            .repository
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.allows(owner) && record.deletion().is_none())
            .cloned()
            .collect();
        Box::pin(async move {
            let mut observed = ObservedConversations {
                conversations: Vec::new(),
                complete: true,
                cursor: None,
            };
            for conversation in records {
                match self.summaries.load(conversation.id()).await {
                    Ok(Some(summary)) if summary.archived() == archived => {
                        observed.conversations.push(ListedConversation {
                            held: None,
                            conversation,
                            summary,
                        });
                    }
                    Ok(_) => {}
                    Err(_) => observed.complete = false,
                }
            }
            observed.conversations.sort_by(|left, right| {
                left.conversation
                    .creation()
                    .requested_at_ms()
                    .cmp(&right.conversation.creation().requested_at_ms())
                    .then_with(|| {
                        left.conversation
                            .id()
                            .to_string()
                            .cmp(&right.conversation.id().to_string())
                    })
            });
            Ok(observed)
        })
    }
}

/// For a service no test lists: refuses, so a test that does list without
/// wiring a listing fails rather than seeing nothing.
pub struct Unlisted;
impl ConversationListing for Unlisted {
    fn changes(
        &self,
        _: &crate::application::Catalogue,
        _: bool,
        _: u64,
        _: Option<crate::application::ChangeCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, crate::application::ChangedConversations> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn listed(
        &self,
        _: &[nessa_conversation_core::ConversationId],
        _: bool,
        _: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn list(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ListedConversations> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn observe(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        _: Option<ObservationCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn owners_of_app(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn owners(&self) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
}

/// Summaries kept in memory. Can refuse to read or to write, so a command's
/// behaviour when the list cannot be kept current is testable.
#[derive(Default)]
pub struct MemorySummaries {
    answer_attempts: Mutex<HashMap<ConversationId, (String, AnswerAttempt)>>,
    pub summaries: Mutex<HashMap<ConversationId, ConversationSummary>>,
    /// Each conversation's decisions, oldest first.
    pub decisions: Mutex<HashMap<ConversationId, Vec<nessa_session_view::view::OwnerDecision>>>,
    pub writes: AtomicUsize,
    pub load_fails: AtomicBool,
    pub record_fails: AtomicBool,
    pub fail_next_decision: AtomicBool,
    pub erase_fails: AtomicBool,
    /// While set, a write panics: whatever wrote it fails on its own task.
    pub record_panics: AtomicBool,
    /// Holds the next `load` after it has read, saying so on the first
    /// sender, until the second channel is let go.
    pub load_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
}
impl ConversationSummaries for MemorySummaries {
    fn bind_answer(
        &self,
        id: &ConversationId,
        ask_id: &str,
        attempt: AnswerAttempt,
    ) -> ConversationFuture<'_, ()> {
        self.answer_attempts
            .lock()
            .unwrap()
            .insert(id.clone(), (ask_id.to_owned(), attempt));
        Box::pin(async { Ok(()) })
    }

    fn answer_attempt(
        &self,
        id: &ConversationId,
        ask_id: &str,
    ) -> ConversationFuture<'_, Option<AnswerAttempt>> {
        let attempt = self
            .answer_attempts
            .lock()
            .unwrap()
            .get(id)
            .filter(|(ask, _)| ask == ask_id)
            .map(|(_, attempt)| attempt.clone());
        Box::pin(async move { Ok(attempt) })
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<ConversationSummary>> {
        let value = self.summaries.lock().unwrap().get(id).cloned();
        let fails = self.load_fails.load(Ordering::SeqCst);
        let gate = self.load_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((entered, release)) = gate {
                let _ = entered.send(());
                let _ = release.await;
            }
            if fails {
                return Err(ConversationError::Metadata);
            }
            Ok(value)
        })
    }
    fn record(
        &self,
        id: &ConversationId,
        summary: ConversationSummary,
        _project_id: &str,
        _settled_by_principal: Option<&str>,
    ) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        Box::pin(async move {
            self.writes.fetch_add(1, Ordering::SeqCst);
            assert!(
                !self.record_panics.load(Ordering::SeqCst),
                "the summary's store fell over"
            );
            if self.record_fails.load(Ordering::SeqCst)
                || (summary.settled().is_some()
                    && self.fail_next_decision.swap(false, Ordering::SeqCst))
            {
                return Err(ConversationError::Metadata);
            }
            {
                use nessa_session_view::view::OwnerDecision;
                let mut decisions = self.decisions.lock().unwrap();
                let kept = decisions.entry(id.clone()).or_default();
                if let Some(ask) = summary.ask() {
                    if !kept.iter().any(|kept| kept.ask.ask_id == ask.ask_id) {
                        kept.push(OwnerDecision {
                            can_show_anyway: false,
                            ask: ask.clone(),
                            outcome: None,
                            auto_pick_paused: false,
                            auto_pick_due_at_ms: None,
                        });
                    }
                }
                if let Some(settled) = summary.settled() {
                    self.answer_attempts.lock().unwrap().remove(&id);
                    match kept
                        .iter_mut()
                        .find(|kept| kept.ask.ask_id == settled.ask.ask_id)
                    {
                        Some(kept) if kept.outcome.is_none() => {
                            kept.outcome = Some(settled.outcome.clone());
                            kept.auto_pick_paused = false;
                        }
                        Some(_) => {}
                        None => kept.push(OwnerDecision {
                            can_show_anyway: false,
                            ask: settled.ask.clone(),
                            outcome: Some(settled.outcome.clone()),
                            auto_pick_paused: false,
                            auto_pick_due_at_ms: None,
                        }),
                    }
                }
            }
            self.summaries.lock().unwrap().insert(id, summary);
            Ok(())
        })
    }
    /// Kept as the store keeps them: each write's waiting ask and settled one.
    fn decisions(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, crate::application::DecisionsRead> {
        let decisions = self
            .decisions
            .lock()
            .unwrap()
            .get(id)
            .map(|kept| kept.iter().rev().cloned().collect())
            .unwrap_or_default();
        Box::pin(async move {
            Ok(crate::application::DecisionsRead {
                decisions,
                complete: true,
            })
        })
    }
    fn asks_waiting(
        &self,
    ) -> ConversationFuture<'_, Vec<(ConversationId, nessa_auth::domain::PrincipalId)>> {
        let waiting = self
            .decisions
            .lock()
            .unwrap()
            .iter()
            .flat_map(|(id, kept)| {
                kept.iter()
                    .filter(|decision| decision.outcome.is_none())
                    .filter_map(|decision| {
                        let person = decision.ask.asked_of.as_deref()?;
                        Some((
                            id.clone(),
                            nessa_auth::domain::PrincipalId::new(person).ok()?,
                        ))
                    })
            })
            .collect();
        Box::pin(async move { Ok(waiting) })
    }
    /// The memory store keeps no owners, so it never offers a pick: auto-pick
    /// is tested against the file store.
    fn auto_picks_waiting(
        &self,
    ) -> ConversationFuture<'_, Vec<crate::application::WaitingAutoPick>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn pause_auto_pick(
        &self,
        id: &ConversationId,
        ask_id: &str,
        paused_at_ms: Option<u64>,
    ) -> ConversationFuture<'_, bool> {
        let mut decisions = self.decisions.lock().unwrap();
        let applied = decisions
            .get_mut(id)
            .and_then(|kept| {
                kept.iter_mut()
                    .find(|kept| kept.ask.ask_id == ask_id && kept.outcome.is_none())
            })
            .map(|kept| kept.auto_pick_paused = paused_at_ms.is_some())
            .is_some();
        Box::pin(async move { Ok(applied) })
    }
    fn stamp_call_pause_ended(
        &self,
        _organization: &nessa_auth::domain::OrganizationId,
        owner: &PrincipalId,
        ended_at_ms: u64,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let mut decisions = self.decisions.lock().unwrap();
        let mut affected = Vec::new();
        for (id, kept) in decisions.iter_mut() {
            let mut changed = false;
            for decision in kept.iter_mut() {
                if decision.outcome.is_none()
                    && decision
                        .ask
                        .asked_of
                        .as_deref()
                        .is_none_or(|asked| asked == owner.as_str())
                {
                    decision.ask.call_pause_ended_at_ms = Some(
                        decision
                            .ask
                            .call_pause_ended_at_ms
                            .unwrap_or(0)
                            .max(ended_at_ms),
                    );
                    changed = true;
                }
            }
            if changed {
                affected.push(id.clone());
            }
        }
        Box::pin(async move { Ok(affected) })
    }
    fn waiting_asks_for_person(
        &self,
        _organization: &nessa_auth::domain::OrganizationId,
        person: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<crate::application::WaitingPersonAsk>> {
        let decisions = self.decisions.lock().unwrap();
        let summaries = self.summaries.lock().unwrap();
        let mut out = Vec::new();
        for (id, kept) in decisions.iter() {
            let title = summaries
                .get(id)
                .and_then(|s| s.title().map(|t| t.as_str().to_owned()))
                .unwrap_or_default();
            for decision in kept {
                if decision.outcome.is_none()
                    && decision
                        .ask
                        .asked_of
                        .as_deref()
                        .is_none_or(|asked| asked == person.as_str())
                {
                    out.push(crate::application::WaitingPersonAsk {
                        conversation: id.clone(),
                        title: title.clone(),
                        running: false,
                        updated_at_ms: decision.ask.asked_at_ms,
                        ask: decision.ask.clone(),
                    });
                }
            }
        }
        Box::pin(async move { Ok(out) })
    }
    fn erase(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        Box::pin(async move {
            if self.erase_fails.load(Ordering::SeqCst) {
                return Err(ConversationError::Metadata);
            }
            self.summaries.lock().unwrap().remove(&id);
            self.decisions.lock().unwrap().remove(&id);
            self.answer_attempts.lock().unwrap().remove(&id);
            Ok(())
        })
    }
}

#[derive(Default)]
pub struct AcceptingCreationAudit;
impl ConversationCreationAudit for AcceptingCreationAudit {
    fn record(&self, _: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

/// Acknowledges every deletion record without keeping it.
pub struct AcceptingDeletionAudit;
impl ConversationDeletionAudit for AcceptingDeletionAudit {
    fn record(&self, _: ConversationDeletionAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

/// Keeps every deletion record it is given, and can refuse instead.
#[derive(Default)]
pub struct RecordingDeletionAudit {
    pub records: Mutex<Vec<ConversationDeletionAuditRecord>>,
    pub refuses: AtomicBool,
    /// Fall over instead of answering.
    pub panics: AtomicBool,
}
impl ConversationDeletionAudit for RecordingDeletionAudit {
    fn record(&self, record: ConversationDeletionAuditRecord) -> ConversationFuture<'_, ()> {
        let refuses = self.refuses.load(Ordering::SeqCst);
        let panics = self.panics.load(Ordering::SeqCst);
        Box::pin(async move {
            assert!(!panics, "the deletion record's sink fell over");
            if refuses {
                return Err(ConversationError::Audit);
            }
            self.records.lock().unwrap().push(record);
            Ok(())
        })
    }
}

/// Keeps every turn-origin record it is given, and can refuse instead, so a
/// submission's behaviour when its origin cannot be recorded is testable.
#[derive(Default)]
pub struct RecordingTurnOriginAudit {
    pub records: Mutex<Vec<crate::application::ConversationTurnOriginAuditRecord>>,
    pub refuses: AtomicBool,
}
impl crate::application::ConversationTurnOriginAudit for RecordingTurnOriginAudit {
    fn record(
        &self,
        record: crate::application::ConversationTurnOriginAuditRecord,
    ) -> ConversationFuture<'_, ()> {
        let refuses = self.refuses.load(Ordering::SeqCst);
        Box::pin(async move {
            if refuses {
                return Err(ConversationError::Audit);
            }
            self.records.lock().unwrap().push(record);
            Ok(())
        })
    }
}

/// Keeps every file-link record it is given, and can refuse instead, so a
/// submission's behaviour when its evidence cannot be committed is testable.
#[derive(Default)]
pub struct RecordingFileLinkAudit {
    pub input_records: Mutex<Vec<crate::application::InputFileAudit>>,
    pub records: Mutex<Vec<ConversationFileLinkAuditRecord>>,
    pub refuses: AtomicBool,
}
impl ConversationFileLinkAudit for RecordingFileLinkAudit {
    fn record_input(
        &self,
        record: crate::application::InputFileAudit,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            if self.refuses.load(Ordering::SeqCst) {
                return Err(ConversationError::Audit);
            }
            self.input_records.lock().unwrap().push(record);
            Ok(())
        })
    }

    fn record(&self, record: ConversationFileLinkAuditRecord) -> ConversationFuture<'_, ()> {
        let refuses = self.refuses.load(Ordering::SeqCst);
        Box::pin(async move {
            if refuses {
                return Err(ConversationError::Audit);
            }
            self.records
                .lock()
                .expect("no test poisons this")
                .push(record);
            Ok(())
        })
    }
}

pub struct TestClock;
impl nessa_auth::application::ports::Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        1_700_000_000_123
    }
}
pub type AskedFor = (String, Option<String>, Option<String>);

#[derive(Default)]
pub struct ProviderFactory {
    pub no_live_model: AtomicBool,
    pub prior_unoffered: AtomicBool,
    pub resolve_refusal: Mutex<Option<ConversationError>>,
    pub initiators: Mutex<Vec<AskedFor>>,
    pub team_briefs: Mutex<Vec<bool>>,
    pub target_error: Mutex<Option<ConversationError>>,
    pub target_offers_full: AtomicBool,
    pub target_model_override: Mutex<Option<String>>,
    pub target_mode_override: Mutex<Option<ApprovalMode>>,
    pub decline_model: AtomicBool,
    /// Deliberately misconfigure the next resolved cold profile for refusal tests.
    pub force_ask_mode: AtomicBool,
    pub model_updates: Mutex<Vec<ProviderIdentity>>,
    pub model_started: Notify,
    pub model_gate: Mutex<Option<Receiver<()>>>,
    /// The next model control fails so, after it is recorded as asked.
    pub model_failure: Mutex<Option<ProviderOperationFailure>>,
    pub mode_updates: Mutex<Vec<ApprovalMode>>,
    pub mode_failure: Mutex<Option<AgentError>>,
    pub mode_started: Notify,
    pub mode_gate: Mutex<Option<Receiver<()>>>,
    pub open_calls: AtomicUsize,
    /// The SDK session each open named: what a host keys its MCP grants to.
    pub opened_sessions:
        Mutex<Vec<Option<nessa_agent_domain::agent_execution::sessions::SessionId>>>,
    /// Each successful open's provider session, and the one it was asked to
    /// restore: `session/resume` of a recorded session, or `None` for new.
    pub provider_opens: Mutex<Vec<(ExecutionSessionId, Option<ExecutionSessionId>)>>,
    pub open_failure: Mutex<Option<AgentError>>,
    pub then_open_failure: Mutex<Option<AgentError>>,
    pub opening: Notify,
    pub open_gate: Mutex<Option<Receiver<()>>>,
    pub executions: Mutex<Vec<String>>,
    pub output_reservations: Mutex<Vec<u32>>,
    /// The next turn fails as it is prepared, before its prompt is sent.
    pub prepare_failure: Mutex<Option<AgentError>>,
    /// When set, the next turn waits as it is prepared, before its prompt is
    /// sent, saying so first, until the test lets it go.
    pub prepare_gate: Mutex<Option<(Arc<Notify>, Receiver<()>)>>,
    pub execution_started: Notify,
    pub execution_gate: Mutex<Option<Receiver<()>>>,
    /// One explicit provider settlement used by failure-path projection tests.
    /// Absence keeps the normal completed response below.
    pub execution_reply: Mutex<Option<ProviderExecutionReply>>,
    /// Where a finished turn's records go, as a real adapter audits them.
    /// Absent, they are dropped.
    pub finish_audit: Mutex<Option<Arc<dyn ExecutionAudit>>>,
    /// Valid observations emitted before an explicit settlement fixture.
    pub execution_updates: Mutex<Vec<ExecutionUpdate>>,
    pub updates_sent: Notify,
    pub after_updates_gate: Mutex<Option<Receiver<()>>>,
    /// The terminal observation failure paired with `execution_reply`.
    ///
    /// Setting this also ends the observation stream, matching an ACP worker
    /// generation that exits after publishing its failed settlement. A failed
    /// reply without this evidence intentionally leaves the synthetic stream
    /// open and does not model that adapter path.
    pub execution_observation_failure: Mutex<Option<ObservationFailure>>,
    /// Number of independent reviews to publish before the execution gate.
    pub request_permission: AtomicUsize,
    /// Questions to ask, as `question`, `question-1`…, before the gate.
    pub ask_questions: Mutex<Vec<AgentQuestion>>,
    /// Every question answer the agent was given, in order.
    pub question_answers: Mutex<Vec<QuestionAnswer>>,
    pub permission_gate: Mutex<Option<Receiver<()>>>,
    /// Every permission answer the agent was given, in order.
    pub permission_answers: Mutex<Vec<PermissionAnswer>>,
    /// Whether the agent's own hooks may answer a review first.
    pub native_hooks: AtomicBool,
    pub uninstructed: AtomicBool,
    /// Offer "Reject once" beside "Allow once", so a refusal can be answered.
    pub offer_deny: AtomicBool,
    /// List a harness "Always allow" (kept past the request) before "Allow
    /// once", as some harnesses order them.
    pub offer_kept_allow_first: AtomicBool,
    /// The input each review carries; `{}` when unset.
    pub review_arguments: Mutex<Option<String>>,
    /// Gate after domain consumption rather than before it.
    pub consume_before_answer_gate: AtomicBool,
    /// Return the controller's actual confirmed selection for successful corpus fixtures.
    pub answer_succeeds: AtomicBool,
    pub answer_failure_needs_close: AtomicBool,
    pub answer_started: Notify,
    pub answer_gate: Mutex<Option<Receiver<()>>>,
    pub answer_failure: Mutex<Option<(AgentError, PermissionSelectionState)>>,
    /// Substitute the custom backend seam without changing the domain owner.
    pub authority_override:
        Mutex<Option<Result<Option<PermissionAuthority>, PermissionAuthorityError>>>,
    pub close_calls: AtomicUsize,
    /// Minted per actual backend instance, independent of a restored session ID.
    pub opened_backend_ids: Mutex<Vec<Uuid>>,
    pub closed_backend_ids: Mutex<Vec<Uuid>>,
    /// Counts turn cancels. Session close does not increment this.
    pub cancel_calls: AtomicUsize,
    pub cancel_turns: Mutex<Vec<String>>,
    pub cancel_started: Notify,
    pub cancel_gate: Mutex<Option<Receiver<()>>>,
    /// What the next turn cancel fails with, once its gate lets it go.
    pub cancel_failure: Mutex<Option<AgentError>>,
    /// The cancel failure says its agent is ending (cleanup required), not
    /// that the session can still be used.
    pub cancel_failure_ends: AtomicBool,
    /// When false, an active turn is refused before any cancel is sent.
    pub turn_cancel: AtomicBool,
    pub close_failure: Mutex<Option<AgentError>>,
    pub close_reports: Mutex<VecDeque<CleanupReport>>,
    pub close_finished: Notify,
    pub close_gate: Mutex<Option<Receiver<()>>>,
    pub close_requests: Mutex<Vec<SessionCloseRequest>>,
    /// Closes running now, and the most that ever ran at once.
    pub closing_now: AtomicUsize,
    pub most_closing: AtomicUsize,
    /// When set, a close yields a few times before it answers, so closes
    /// started together run beside each other.
    pub slow_close: AtomicBool,
    /// This many closes, the first to start, wait for `closes_released`
    /// before they answer, as an agent that will not stop does.
    pub stalled_closes: Mutex<usize>,
    pub closes_released: AtomicBool,
    pub close_release: Notify,
    /// Whether the agent agreed to take images, and its model can see them.
    pub image_input: AtomicBool,
    /// Whether the attached agent can inject a steer into the active turn.
    pub native_steering: AtomicBool,
    /// Whether the agent can resume a recorded provider session.
    pub session_resume: AtomicBool,
    pub offered_from_open: AtomicUsize,
    /// Whether a steer is taken into the running turn; otherwise steering
    /// is refused as unsupported.
    pub inject_steers: AtomicBool,
    pub steers_wait_for_a_turn: AtomicBool,
    pub steers_find_no_agent: AtomicBool,
    pub steer_gate: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    /// Set while the agent's answer is not known, as during a restoration.
    pub answer_unknown: AtomicBool,
    /// Whether the selected model is offered images: it records image limits
    /// and the binding passes them on. A separate fact from what the agent
    /// advertised, and the two can disagree.
    pub model_images: AtomicBool,
    /// Every image a dispatched request referred to, in order.
    pub images: Mutex<Vec<ImageReference>>,
    /// Every message dispatched, whole, in order: who wrote it and what
    /// apps gave with it as much as what it said.
    pub messages: Mutex<Vec<UserMessage>>,
}

/// What a conversation holds, as a list a test writes. Remembers every release.
#[derive(Default)]
pub struct MemoryAttachments {
    pub images_only_for: Mutex<Option<(AgentId, String)>>,
    pub images_asked: Mutex<Vec<(AgentId, String)>>,
    pub uploads: Mutex<
        Vec<(
            OrganizationId,
            ConversationId,
            nessa_agent_domain::agent_execution::prompts::UploadedFileReference,
        )>,
    >,
    pub held: Mutex<Vec<(OrganizationId, ConversationId, ImageReference)>>,
    pub asked: AtomicUsize,
    pub releases: Mutex<Vec<AttachmentRelease>>,
    pub release_fails: AtomicBool,
    /// When set, `release` notifies [`Self::release_entered`] and waits for
    /// this before it records the release. A test looks at the slot there.
    pub hold_release: Mutex<Option<oneshot::Receiver<()>>>,
    pub release_entered: Notify,
    /// The files a fetch reads back, by their SHA-256 in lowercase hex, and
    /// whose conversation each is.
    pub files: Mutex<Vec<(ConversationId, String, Vec<u8>)>>,
    /// Answers the next ranges give before any is read, in order.
    pub range_errors: Mutex<VecDeque<crate::application::HeldRangeError>>,
    /// Every range read: whose, and from where.
    pub ranges: Mutex<Vec<(String, u64)>>,
    /// When set, every file is let go once this many ranges were read.
    pub let_go_after: Mutex<Option<usize>>,
    /// Full fetch ranges wait for true (or sender drop). One-byte service probes
    /// proceed; the host fixture's start gate lets all probes finish first.
    pub hold_ranges: Mutex<Option<tokio::sync::watch::Receiver<bool>>>,
    /// Ranges being read now, and the most ever read at once.
    pub reading: AtomicUsize,
    pub most_reading: AtomicUsize,
}
impl MemoryAttachments {
    fn read_range(
        &self,
        range: crate::application::HeldRange,
    ) -> Result<Vec<u8>, crate::application::HeldRangeError> {
        use crate::application::HeldRangeError;
        {
            if let Some(error) = self.range_errors.lock().unwrap().pop_front() {
                return Err(error);
            }
            {
                let mut ranges = self.ranges.lock().unwrap();
                if self
                    .let_go_after
                    .lock()
                    .unwrap()
                    .is_some_and(|after| ranges.len() >= after)
                {
                    self.files.lock().unwrap().clear();
                }
                ranges.push((range.principal_id.clone(), range.offset));
            }
            let digest = range.file.digest().to_hex();
            let files = self.files.lock().unwrap();
            let (_, _, bytes) = files
                .iter()
                .find(|(conversation, held, bytes)| {
                    *conversation == range.conversation_id
                        && *held == digest
                        && bytes.len() as u64 == range.file.size()
                })
                .ok_or(HeldRangeError::NotHeld)?;
            let start = usize::try_from(range.offset).map_err(|_| HeldRangeError::Unavailable)?;
            if start >= bytes.len() || range.max_bytes == 0 {
                return Err(HeldRangeError::Unavailable);
            }
            let end = bytes.len().min(start + range.max_bytes.min(32 * 1024));
            Ok(bytes[start..end].to_vec())
        }
    }
}
impl ConversationAttachments for MemoryAttachments {
    fn holds_file<'a>(
        &'a self,
        organization: &'a OrganizationId,
        conversation: &'a ConversationId,
        file: &'a nessa_agent_domain::agent_execution::prompts::UploadedFileReference,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            Ok(self
                .uploads
                .lock()
                .unwrap()
                .iter()
                .any(|held| &held.0 == organization && &held.1 == conversation && &held.2 == file))
        })
    }

    fn offers_images(&self, agent: nessa_types::agents::AgentId, model: &str) -> bool {
        self.images_asked
            .lock()
            .unwrap()
            .push((agent, model.to_owned()));
        self.images_only_for
            .lock()
            .unwrap()
            .as_ref()
            .is_none_or(|(only, id)| *only == agent && id == model)
    }
    fn read_held(
        &self,
        range: crate::application::HeldRange,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Vec<u8>, crate::application::HeldRangeError>>
                + Send
                + '_,
        >,
    > {
        Box::pin(async move {
            let now = self.reading.fetch_add(1, Ordering::SeqCst) + 1;
            self.most_reading.fetch_max(now, Ordering::SeqCst);
            let hold = if range.max_bytes > 1 {
                self.hold_ranges.lock().unwrap().clone()
            } else {
                None
            };
            if let Some(mut hold) = hold {
                let _ = hold.wait_for(|released| *released).await;
            }
            let read = self.read_range(range);
            self.reading.fetch_sub(1, Ordering::SeqCst);
            read
        })
    }
    fn holds<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        image: &'a ImageReference,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            Ok(self.held.lock().unwrap().iter().any(|held| {
                held.0 == *organization_id && held.1 == *conversation_id && held.2 == *image
            }))
        })
    }
    fn release(&self, release: AttachmentRelease) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            let parked = self.hold_release.lock().unwrap().take();
            if let Some(wait) = parked {
                self.release_entered.notify_one();
                let _ = wait.await;
            }
            self.held.lock().unwrap().retain(|held| {
                held.0 != release.organization_id || held.1 != release.conversation_id
            });
            self.releases.lock().unwrap().push(release);
            if self.release_fails.load(Ordering::SeqCst) {
                return Err(ConversationError::Audit);
            }
            Ok(())
        })
    }
    fn release_file<'a>(
        &'a self,
        release: AttachmentRelease,
        file: &'a nessa_agent_ports::agent_execution::sessions::PublishedFile,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            if self.release_fails.load(Ordering::SeqCst) {
                return Err(ConversationError::AttachmentCleanup {
                    storage_failures: 1,
                    audit_failures: 0,
                });
            }
            let digest = file.digest().to_hex();
            let mut files = self.files.lock().unwrap();
            let before = files.len();
            files.retain(|(conversation, held, bytes)| {
                *conversation != release.conversation_id
                    || *held != digest
                    || bytes.len() as u64 != file.size()
            });
            let released = files.len() != before;
            drop(files);
            self.releases.lock().unwrap().push(release);
            Ok(released)
        })
    }
}

/// The in-process environment a service fixture runs commands in.
pub fn in_process_environment() -> crate::application::Environments {
    crate::infrastructure::in_process_environment().into()
}

/// The clock a message commit records with when a test has no frozen clock.
pub fn runtime_message_commit_clock(
) -> Arc<dyn nessa_agent_ports::agent_execution::sessions::MessageCommitClock> {
    Arc::new(nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new())
}

/// The deletion budgets every test service runs with. Test values, not the
/// table's: composition's own test holds the gateway to the table.
pub const DELETION_BUDGETS: ConversationDeletionBudgets = ConversationDeletionBudgets {
    stop: std::time::Duration::from_secs(10),
    history_lease: std::time::Duration::from_secs(2),
};

/// An agent that offers no way to delete its own record of a session.
pub struct NotSupportedEraser;
impl ProviderSessionEraser for NotSupportedEraser {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::NotSupported) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}
/// The one configured agent, registered as offering no delete of its own
/// record: what these fixtures delete needs an agent that can be asked.
pub fn claude_erasers() -> ProviderSessionErasers {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CLAUDE, Arc::new(NotSupportedEraser));
    erasers
}

/// A service whose agent takes images when `image_input`, over `attachments`.
pub fn image_fixture(
    image_input: bool,
    attachments: Option<Arc<dyn ConversationAttachments>>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    image_fixture_with_model(image_input, image_input, attachments)
}

pub fn image_fixture_with_model(
    image_input: bool,
    model_images: bool,
    attachments: Option<Arc<dyn ConversationAttachments>>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(image_input, Ordering::SeqCst);
    provider.model_images.store(model_images, Ordering::SeqCst);
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    let summaries = Arc::new(MemorySummaries::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: repository.clone(),
                summaries,
            }),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    (service, provider, repository, storage)
}
/// A service that can start exactly one agent.
///
/// Most of these tests are about what happens while a conversation runs, not
/// about which agent it runs on, so they configure the one agent and let every
/// creation take it by default.
pub fn only(provider: Arc<dyn AgentProvider>) -> ConversationAgents {
    ConversationAgents::new(
        HashMap::from([(
            AgentId::CLAUDE,
            ConversationAgent {
                workspace: None,
                provider,
                execution_audit: Arc::new(AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )]),
        AgentId::CLAUDE,
    )
    .expect("one configured agent is its own default")
}
struct ModeAgentSource {
    provider: Arc<ProviderFactory>,
    audit: Arc<dyn ExecutionAudit>,
}
impl ConversationAgentSource for ModeAgentSource {
    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        _: &'a crate::application::AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        self.resolve_for(agent, model, mode)
    }
    fn resolve_briefed<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        brief: &'a crate::application::AgentBrief,
    ) -> ConversationAgentFuture<'a> {
        self.provider.initiators.lock().unwrap().push((
            model.to_owned(),
            brief
                .initiator
                .as_ref()
                .map(|actor| actor.principal_id().to_owned()),
            brief.conversation.as_ref().map(ToString::to_string),
        ));
        self.provider.team_briefs.lock().unwrap().push(brief.team);
        match &brief.place {
            None => self.resolve_for(agent, model, mode),
            Some(place) => self.resolve_in(agent, model, mode, place),
        }
    }
    fn admit_model<'a>(
        &'a self,
        _agent: AgentId,
        model: &'a str,
        brief: &'a crate::application::AgentBrief,
    ) -> crate::application::ConversationFuture<'a, ()> {
        self.provider.initiators.lock().unwrap().push((
            model.to_owned(),
            brief
                .initiator
                .as_ref()
                .map(|actor| actor.principal_id().to_owned()),
            brief.conversation.as_ref().map(ToString::to_string),
        ));
        self.provider.team_briefs.lock().unwrap().push(brief.team);
        if model == "test" && self.provider.prior_unoffered.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::ModelNotOfferedByProvider) });
        }
        Box::pin(async { Ok(()) })
    }
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        let found = (agent == AgentId::CLAUDE).then(|| self.for_mode(ApprovalMode::Ask));
        Box::pin(async move { Ok(found) })
    }
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        let mode = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        if model == "test" && self.provider.prior_unoffered.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::ModelNotOfferedByProvider) });
        }
        if let Some(error) = self.provider.resolve_refusal.lock().unwrap().clone() {
            return Box::pin(async move { Err(error) });
        }
        if model == "second-model" {
            if let Some(error) = self.provider.target_error.lock().unwrap().take() {
                return Box::pin(async move { Err(error) });
            }
        }
        if model == "second-model"
            && mode != ApprovalMode::Ask
            && !self.provider.target_offers_full.load(Ordering::SeqCst)
        {
            return Box::pin(async { Err(ConversationError::ApprovalModeUnavailable) });
        }
        let found =
            (agent == AgentId::CLAUDE && matches!(model, "test" | "second-model")).then(|| {
                let mode = if self.provider.force_ask_mode.load(Ordering::SeqCst) {
                    ApprovalMode::Ask
                } else {
                    mode
                };
                let mode = if model == "second-model" {
                    self.provider
                        .target_mode_override
                        .lock()
                        .unwrap()
                        .unwrap_or(mode)
                } else {
                    mode
                };
                let mut selected = self.for_mode(mode);
                let replacement = self.provider.target_model_override.lock().unwrap();
                let actual = if model == "second-model" {
                    replacement.as_deref().unwrap_or(model)
                } else {
                    model
                };
                selected.provider = Arc::new(
                    Provider::new(self.provider.clone())
                        .with_mode(mode)
                        .with_model(actual),
                );
                if model == "second-model" {
                    selected.reserved_output_tokens = 2048;
                }
                selected
            });
        Box::pin(async move { Ok(found) })
    }
}
impl ModeAgentSource {
    fn for_mode(&self, mode: ApprovalMode) -> ConversationAgent {
        ConversationAgent {
            workspace: None,
            provider: Arc::new(Provider::new(self.provider.clone()).with_mode(mode)),
            execution_audit: self.audit.clone(),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        }
    }
}
#[derive(Default)]
pub struct RecordingModeExecutionAudit {
    pub records: Mutex<Vec<ExecutionAuditRecord>>,
}
impl ExecutionAudit for RecordingModeExecutionAudit {
    fn record(
        &self,
        record: ExecutionAuditRecord,
    ) -> nessa_agent_ports::agent_execution::agents::AgentFuture<'_, ()> {
        self.records.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}
pub fn mode_agents(
    provider: Arc<ProviderFactory>,
    audit: Arc<dyn ExecutionAudit>,
) -> ConversationAgents {
    ConversationAgents::from_source(
        HashSet::from([AgentId::CLAUDE]),
        AgentId::CLAUDE,
        Arc::new(ModeAgentSource { provider, audit }),
    )
    .unwrap()
}
pub fn mode_fixture() -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<RecordingModeExecutionAudit>,
    Arc<RecordingModeAudit>,
) {
    mode_fixture_with_summaries(Arc::new(MemorySummaries::default()))
}
pub fn mode_fixture_with_summaries(
    summaries: Arc<MemorySummaries>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<RecordingModeExecutionAudit>,
    Arc<RecordingModeAudit>,
) {
    mode_fixture_with_storage(summaries, Arc::new(InMemoryStorage::new()))
}
pub fn mode_fixture_with_storage(
    summaries: Arc<MemorySummaries>,
    storage: Arc<dyn SessionStorage>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<RecordingModeExecutionAudit>,
    Arc<RecordingModeAudit>,
) {
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let execution_audit = Arc::new(RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(RecordingModeAudit::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: mode_agents(provider.clone(), execution_audit.clone()),
            storage,
            metadata: repository.clone(),
            mode_audit: mode_audit.clone(),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            attachments: None,
            summaries,
            listing: Arc::new(Unlisted),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    (service, provider, repository, execution_audit, mode_audit)
}
pub fn fixture(
    limits: ConversationLimits,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    fixture_in(
        limits,
        crate::infrastructure::in_process_environment().into(),
    )
}

/// [`fixture`], running its conversations in `environment`.
pub fn fixture_in(
    limits: ConversationLimits,
    environment: crate::application::Environments,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    let summaries = Arc::new(MemorySummaries::default());
    let repository = Arc::new(MemoryRepository::default());
    assemble(
        limits,
        environment,
        Arc::new(MemoryListing {
            repository: repository.clone(),
            summaries: summaries.clone(),
        }),
        repository,
        Arc::new(InMemoryStorage::new()),
        summaries,
    )
}

pub fn fixture_with_summaries(
    limits: ConversationLimits,
) -> (
    ConversationService,
    Arc<MemoryRepository>,
    Arc<MemorySummaries>,
) {
    let summaries = Arc::new(MemorySummaries::default());
    let repository = Arc::new(MemoryRepository::default());
    let (service, _, repository, _) = assemble(
        limits,
        crate::infrastructure::in_process_environment().into(),
        Arc::new(MemoryListing {
            repository: repository.clone(),
            summaries: summaries.clone(),
        }),
        repository,
        Arc::new(InMemoryStorage::new()),
        summaries.clone(),
    );
    (service, repository, summaries)
}

/// [`fixture`], listing conversations from `listing` instead of the memory store.
pub fn fixture_with_listing(
    limits: ConversationLimits,
    listing: Arc<dyn crate::application::ConversationListing>,
) -> ConversationService {
    assemble(
        limits,
        crate::infrastructure::in_process_environment().into(),
        listing,
        Arc::new(MemoryRepository::default()),
        Arc::new(InMemoryStorage::new()),
        Arc::new(MemorySummaries::default()),
    )
    .0
}

/// [`fixture`], deciding access with `access_policy`.
pub fn fixture_with_policy(
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> (ConversationService, Arc<ProviderFactory>) {
    let summaries = Arc::new(MemorySummaries::default());
    let repository = Arc::new(MemoryRepository::default());
    let (service, provider, _, _) = assemble_with(
        Chosen {
            agents: |provider| mode_agents(provider, Arc::new(AcceptingAudit)),
            access_policy,
        },
        ConversationLimits::default(),
        crate::infrastructure::in_process_environment().into(),
        Arc::new(MemoryListing {
            repository: repository.clone(),
            summaries: summaries.clone(),
        }),
        repository,
        Arc::new(InMemoryStorage::new()),
        summaries,
    );
    (service, provider)
}

fn assemble(
    limits: ConversationLimits,
    environment: crate::application::Environments,
    listing: Arc<dyn crate::application::ConversationListing>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    assemble_with(
        Chosen {
            agents: |provider| only(Arc::new(Provider::new(provider))),
            access_policy: crate::conversation_test_support::access_policy(),
        },
        limits,
        environment,
        listing,
        repository,
        storage,
        summaries,
    )
}

struct Chosen {
    agents: fn(Arc<ProviderFactory>) -> ConversationAgents,
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
}

fn assemble_with(
    chosen: Chosen,
    limits: ConversationLimits,
    environment: crate::application::Environments,
    listing: Arc<dyn crate::application::ConversationListing>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    Arc<InMemoryStorage>,
) {
    let provider = Arc::new(ProviderFactory::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: chosen.access_policy,
            agents: (chosen.agents)(provider.clone()),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries,
            listing,
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment,
        },
        limits,
        None,
    )
    .unwrap();
    (service, provider, repository, storage)
}
#[derive(Clone)]
pub struct Provider {
    factory: Arc<ProviderFactory>,
    configured_capabilities: EffectiveCapabilities,
    approval_mode: ApprovalMode,
    model: String,
    /// What its identity's context fingerprints: here, `test`; started on a
    /// host ([`AgentProvider::on_host`]), that host's workspace, as a real
    /// binding's fingerprint takes the workspace it works in.
    context: String,
    /// The provider name its identity carries, as a binding names itself.
    name: String,
}
impl Provider {
    pub fn new(factory: Arc<ProviderFactory>) -> Self {
        let configured_capabilities = capabilities(factory.model_images.load(Ordering::SeqCst));
        Self {
            factory,
            configured_capabilities,
            approval_mode: ApprovalMode::Ask,
            model: "test".into(),
            context: "test".into(),
            name: "gateway-test".into(),
        }
    }
    /// The same provider under another binding's name: another agent.
    pub fn with_name(mut self, name: &str) -> Self {
        self.name = name.into();
        self
    }
    pub fn with_model(mut self, model: &str) -> Self {
        self.model = model.into();
        self.configured_capabilities =
            capabilities_for_model(self.factory.model_images.load(Ordering::SeqCst), model);
        self
    }
    pub fn with_mode(mut self, mode: ApprovalMode) -> Self {
        self.approval_mode = mode;
        self
    }
}
impl AgentProvider for Provider {
    fn offered(&self) -> bool {
        self.factory.open_calls.load(Ordering::SeqCst)
            >= self.factory.offered_from_open.load(Ordering::SeqCst)
    }
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn model_change_context(&self) -> Option<String> {
        (!self.factory.no_live_model.load(Ordering::SeqCst)).then(|| "server-test-context".into())
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        _effort: Option<EffortLevel>,
        _traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        let mut configured = self.clone();
        configured.approval_mode =
            mode.ok_or_else(|| AgentError::Configuration("missing approval preset".into()))?;
        Ok(Arc::new(configured))
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        Some(self.approval_mode)
    }
    fn instructed(&self) -> bool {
        !self.factory.uninstructed.load(Ordering::SeqCst)
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new(&self.name, &self.model, &self.context).unwrap()
    }
    fn on_host(
        &self,
        host: Arc<dyn nessa_agent_ports::agent_execution::providers::HarnessHost>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(Arc::new(Self {
            context: host.workspace().display().to_string(),
            ..self.clone()
        }))
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.configured_capabilities
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async move {
            let (session, restore, _control) = request.into_parts();
            self.factory.opened_sessions.lock().unwrap().push(session);
            self.factory.open_calls.fetch_add(1, Ordering::SeqCst);
            self.factory.opening.notify_one();
            let gate = self.factory.open_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            let failure = self.factory.open_failure.lock().unwrap().take();
            if let Some(error) = failure {
                let next = self.factory.then_open_failure.lock().unwrap().take();
                *self.factory.open_failure.lock().unwrap() = next;
                return Err(ProviderOpenError::no_resources(error));
            }
            let (sender, receiver) = mpsc::unbounded_channel();
            let session_id = restore
                .clone()
                .unwrap_or_else(|| ExecutionSessionId::new(Uuid::new_v4().to_string()).unwrap());
            self.factory
                .provider_opens
                .lock()
                .unwrap()
                .push((session_id.clone(), restore));
            let controller = ExecutionController::new(session_id.clone());
            let authority = controller.permission_authority_source();
            let instance_id = Uuid::new_v4();
            self.factory
                .opened_backend_ids
                .lock()
                .unwrap()
                .push(instance_id);
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    session_id,
                    Arc::new(Backend {
                        instance_id,
                        factory: self.factory.clone(),
                        sender: Mutex::new(Some(sender)),
                        controller: Mutex::new(controller),
                        authority,
                    }),
                    self.configured_capabilities.clone(),
                ),
                events: Box::new(Events {
                    receiver,
                    factory: self.factory.clone(),
                }),
            })
        })
    }
}
struct Events {
    receiver: mpsc::UnboundedReceiver<ExecutionEvent>,
    factory: Arc<ProviderFactory>,
}
impl ExecutionEventStream for Events {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async move {
            match self.receiver.recv().await {
                Some(event) => Ok(Some(event)),
                None => match self
                    .factory
                    .execution_observation_failure
                    .lock()
                    .unwrap()
                    .take()
                {
                    Some(failure) => Err(failure),
                    None => Ok(None),
                },
            }
        })
    }
}
struct Backend {
    instance_id: Uuid,
    controller: Mutex<ExecutionController>,
    authority: PermissionAuthoritySource,
    factory: Arc<ProviderFactory>,
    sender: Mutex<Option<mpsc::UnboundedSender<ExecutionEvent>>>,
}
impl Backend {
    /// Hand a finished turn's records to `finish_audit`, when one is set.
    async fn audit_finish(&self, records: Vec<ExecutionAuditRecord>) {
        let audit = self.factory.finish_audit.lock().unwrap().clone();
        if let Some(audit) = audit {
            for record in records {
                audit.record(record).await.unwrap();
            }
        }
    }
}
impl ProviderSessionBackend for Backend {
    fn set_model(
        &self,
        change: ModelChange,
        capabilities: EffectiveCapabilities,
    ) -> ProviderOperationFuture<'_, ModelChangeEffect> {
        Box::pin(async move {
            self.factory
                .model_updates
                .lock()
                .unwrap()
                .push(change.after().clone());
            self.factory.model_started.notify_one();
            let gate = self.factory.model_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            if self.factory.decline_model.load(Ordering::SeqCst) {
                return Err(
                    change.declined_before_send(AgentError::Configuration("declined".into()))
                );
            }
            if let Some(failure) = self.factory.model_failure.lock().unwrap().take() {
                return Err(failure);
            }
            Ok(ModelChangeEffect::new(
                change.after().clone(),
                capabilities,
                Some(ApprovalMode::Ask),
                None,
                ModelChangeTiming::NextTurn,
            ))
        })
    }
    fn permission_authority(
        &self,
    ) -> Result<Option<PermissionAuthority>, PermissionAuthorityError> {
        self.factory
            .authority_override
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| self.authority.read())
    }
    fn supports_turn_cancel(&self) -> bool {
        self.factory.turn_cancel.load(Ordering::SeqCst)
    }
    fn cancel_turn(
        &self,
        turn: nessa_agent_domain::agent_execution::executions::ExecutionId,
    ) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            self.factory.cancel_calls.fetch_add(1, Ordering::SeqCst);
            self.factory
                .cancel_turns
                .lock()
                .unwrap()
                .push(turn.as_str().to_owned());
            self.factory.cancel_started.notify_one();
            let gate = self.factory.cancel_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            if let Some(error) = self.factory.cancel_failure.lock().unwrap().take() {
                return Err(ProviderOperationFailure::new(
                    error,
                    if self.factory.cancel_failure_ends.load(Ordering::SeqCst) {
                        ProviderSessionState::CleanupRequired
                    } else {
                        ProviderSessionState::Usable
                    },
                ));
            }
            Ok(())
        })
    }
    fn set_approval_mode(&self, mode: ApprovalMode) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            self.factory.mode_updates.lock().unwrap().push(mode);
            self.factory.mode_started.notify_one();
            let gate = self.factory.mode_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            if let Some(error) = self.factory.mode_failure.lock().unwrap().take() {
                return Err(ProviderOperationFailure::new(
                    error,
                    ProviderSessionState::CleanupRequired,
                ));
            }
            Ok(())
        })
    }
    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        ProviderOperationCapabilities {
            image_input: self.factory.image_input.load(Ordering::SeqCst),
            negotiated: !self.factory.answer_unknown.load(Ordering::SeqCst),
            native_hooks_allowed: self.factory.native_hooks.load(Ordering::SeqCst),
            native_steering: self.factory.native_steering.load(Ordering::SeqCst),
            session_resume: self.factory.session_resume.load(Ordering::SeqCst),
            ..ProviderOperationCapabilities::default()
        }
    }
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        let gate = self.factory.prepare_gate.lock().unwrap().take();
        Box::pin(async move {
            if let Some((began, go)) = gate {
                began.notify_one();
                let _ = go.await;
            }
            match self.factory.prepare_failure.lock().unwrap().take() {
                Some(error) => Err(ProviderOperationFailure::new(
                    error,
                    ProviderSessionState::Usable,
                )),
                None => Ok(()),
            }
        })
    }
    fn steer<'a>(
        &'a self,
        _: nessa_agent_domain::agent_execution::executions::ExecutionId,
        input: ProviderInputFuture,
        _: &'a EffectiveCapabilities,
        started: &'a (dyn Fn() + Send + Sync),
    ) -> ProviderOperationFuture<'a, SteeringOutcome> {
        Box::pin(async move {
            input.await.map_err(|error| {
                started();
                ProviderOperationFailure::new(error, ProviderSessionState::Usable)
            })?;
            started();
            let gate = self.factory.steer_gate.lock().unwrap().take();
            if let Some((entered, release)) = gate {
                entered.send(()).unwrap();
                release.await.unwrap();
            }
            if self.factory.steers_wait_for_a_turn.load(Ordering::SeqCst) {
                return Ok(SteeringOutcome::PromptRequired);
            }
            if self.factory.steers_find_no_agent.load(Ordering::SeqCst) {
                return Err(ProviderOperationFailure::new(
                    AgentError::AgentUnavailable,
                    ProviderSessionState::Usable,
                ));
            }
            if self.factory.inject_steers.load(Ordering::SeqCst) {
                return Ok(SteeringOutcome::Injected);
            }
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("provider does not support steering".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let request = match input.await {
                Ok(input) => input,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            self.controller
                .lock()
                .unwrap()
                .begin_execution(request.execution_id.clone())
                .unwrap();
            self.factory
                .output_reservations
                .lock()
                .unwrap()
                .push(request.reserved_output_tokens);
            self.factory
                .executions
                .lock()
                .unwrap()
                .push(request.execution_id.as_str().into());
            self.factory
                .images
                .lock()
                .unwrap()
                .extend_from_slice(request.user_message.images());
            self.factory
                .messages
                .lock()
                .unwrap()
                .push(request.user_message.clone());
            self.factory.execution_started.notify_one();
            let gate = self.factory.execution_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            for update in self.factory.execution_updates.lock().unwrap().drain(..) {
                let _ = self
                    .sender
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .send(ExecutionEvent::new(request.execution_id.clone(), update));
            }
            self.factory.updates_sent.notify_one();
            let after_updates = self.factory.after_updates_gate.lock().unwrap().take();
            if let Some(gate) = after_updates {
                let _ = gate.await;
            }
            let explicit = self.factory.execution_reply.lock().unwrap().take();
            if let Some(reply) = explicit {
                let finished = self
                    .controller
                    .lock()
                    .unwrap()
                    .finish_execution(&request.execution_id, Ok(ExecutionOutcome::Completed))
                    .unwrap();
                self.audit_finish(finished).await;
                if self
                    .factory
                    .execution_observation_failure
                    .lock()
                    .unwrap()
                    .is_some()
                {
                    self.sender.lock().unwrap().take();
                }
                return reply;
            }
            let questions = std::mem::take(&mut *self.factory.ask_questions.lock().unwrap());
            let asked = !questions.is_empty();
            for (index, question) in questions.into_iter().enumerate() {
                let id = if index == 0 {
                    "question".to_owned()
                } else {
                    format!("question-{index}")
                };
                let event = self
                    .controller
                    .lock()
                    .unwrap()
                    .ask_question(
                        &request.execution_id,
                        QuestionId::new(id).unwrap(),
                        question,
                    )
                    .unwrap()
                    .event();
                let _ = self.sender.lock().unwrap().as_ref().unwrap().send(event);
            }
            let reviews = self.factory.request_permission.load(Ordering::SeqCst);
            if asked && reviews == 0 {
                let gate = self.factory.permission_gate.lock().unwrap().take();
                if let Some(gate) = gate {
                    let _ = gate.await;
                }
            }
            if reviews != 0 {
                for index in 0..reviews {
                    let permission = if index == 0 {
                        "permission".to_owned()
                    } else {
                        format!("permission-{index}")
                    };
                    let tool = if index == 0 {
                        "tool".to_owned()
                    } else {
                        format!("tool-{index}")
                    };
                    let mut choices = Vec::new();
                    if self.factory.offer_kept_allow_first.load(Ordering::SeqCst) {
                        choices.push(
                            PermissionOption::new(
                                PermissionOptionId::new("allow-always").unwrap(),
                                "Always allow",
                                PermissionDecision::new(
                                    PermissionEffect::Allow,
                                    PermissionScope::request(),
                                ),
                            )
                            .unwrap()
                            .kept_by_the_harness(),
                        );
                    }
                    choices.push(
                        PermissionOption::new(
                            PermissionOptionId::new("allow").unwrap(),
                            "Allow once",
                            PermissionDecision::new(
                                PermissionEffect::Allow,
                                PermissionScope::request(),
                            ),
                        )
                        .unwrap(),
                    );
                    if self.factory.offer_deny.load(Ordering::SeqCst) {
                        choices.push(
                            PermissionOption::new(
                                PermissionOptionId::new("reject").unwrap(),
                                "Reject once",
                                PermissionDecision::new(
                                    PermissionEffect::Deny,
                                    PermissionScope::request(),
                                ),
                            )
                            .unwrap(),
                        );
                    }
                    let options =
                        PermissionOptions::new(choices, &PermissionOfferPolicy::once_only())
                            .unwrap();
                    let event = self
                        .controller
                        .lock()
                        .unwrap()
                        .request_permission(
                            &request.execution_id,
                            PermissionId::new(&permission).unwrap(),
                            ToolCallUpdate::new(
                                ToolCallId::new(&tool).unwrap(),
                                None,
                                None,
                                None,
                                None,
                                None,
                            ),
                            ToolReviewInput {
                                name: "write_file".into(),
                                arguments_json: self
                                    .factory
                                    .review_arguments
                                    .lock()
                                    .unwrap()
                                    .clone()
                                    .unwrap_or_else(|| "{}".into()),
                            },
                            options,
                            None,
                        )
                        .unwrap();
                    let _ = self.sender.lock().unwrap().as_ref().unwrap().send(event);
                }
                let gate = self.factory.permission_gate.lock().unwrap().take();
                if let Some(gate) = gate {
                    let _ = gate.await;
                }
            }
            let _ = self
                .sender
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .send(ExecutionEvent::new(
                    request.execution_id.clone(),
                    ExecutionUpdate::Message(MessageChunk::text(format!(
                        "Response: {}",
                        request.user_message.text_str()
                    ))),
                ));
            let _ = self
                .sender
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .send(ExecutionEvent::new(
                    request.execution_id.clone(),
                    ExecutionUpdate::Finished(ExecutionOutcome::Completed),
                ));
            let finished = self
                .controller
                .lock()
                .unwrap()
                .finish_execution(&request.execution_id, Ok(ExecutionOutcome::Completed))
                .unwrap();
            self.audit_finish(finished).await;
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(Ok(ExecutionOutcome::Completed)),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_question(&self, answer: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let controller = self.controller.lock().unwrap();
            // The owner of the question compares the key it was shown under.
            if answer
                .key
                .as_deref()
                .is_some_and(|key| controller.question_key(&answer.id).as_deref() != Some(key))
            {
                return Err(ProviderOperationFailure::new(
                    AgentError::StalePermission,
                    ProviderSessionState::Usable,
                ));
            }
            controller.close_question(&answer.id);
            let closed = ExecutionEvent::new(
                answer.execution_id.clone(),
                ExecutionUpdate::QuestionClosed {
                    id: answer.id.clone(),
                },
            );
            drop(controller);
            self.factory.question_answers.lock().unwrap().push(answer);
            let _ = self.sender.lock().unwrap().as_ref().unwrap().send(closed);
            Ok(())
        })
    }
    fn answer_permission(
        &self,
        answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async move {
            self.factory
                .permission_answers
                .lock()
                .unwrap()
                .push(answer.clone());
            if self.factory.answer_succeeds.load(Ordering::SeqCst) {
                return self
                    .controller
                    .lock()
                    .unwrap()
                    .answer_permission(answer)
                    .map_err(|error| {
                        ProviderOperationFailure::permission_answer(
                            error,
                            ProviderSessionState::Usable,
                            PermissionSelectionState::Pending,
                        )
                    });
            }
            let consume_first = self
                .factory
                .consume_before_answer_gate
                .load(Ordering::SeqCst);
            if consume_first {
                self.controller
                    .lock()
                    .unwrap()
                    .answer_permission(answer.clone())
                    .map_err(|error| {
                        ProviderOperationFailure::permission_answer(
                            error,
                            ProviderSessionState::Usable,
                            PermissionSelectionState::Pending,
                        )
                    })?;
            }
            self.factory.answer_started.notify_one();
            let gate = self.factory.answer_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            let (error, selection) = self
                .factory
                .answer_failure
                .lock()
                .unwrap()
                .clone()
                .unwrap_or((
                    AgentError::StalePermission,
                    PermissionSelectionState::Pending,
                ));
            if selection == PermissionSelectionState::Consumed && !consume_first {
                self.controller
                    .lock()
                    .unwrap()
                    .answer_permission(answer)
                    .map_err(|error| {
                        ProviderOperationFailure::permission_answer(
                            error,
                            ProviderSessionState::Usable,
                            PermissionSelectionState::Pending,
                        )
                    })?;
            }
            let needs_close = &self.factory.answer_failure_needs_close;
            let session = if needs_close.load(Ordering::SeqCst) {
                ProviderSessionState::CleanupRequired
            } else {
                ProviderSessionState::Usable
            };
            Err(ProviderOperationFailure::permission_answer(
                error, session, selection,
            ))
        })
    }
    fn cancel_permission(
        &self,
        request: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async move {
            let settles = self.factory.answer_succeeds.load(Ordering::SeqCst);
            let cancelled = if settles {
                self.controller.lock().unwrap().cancel_review(request)
            } else {
                Err(AgentError::StalePermission)
            };
            cancelled
                .map_err(|error| ProviderOperationFailure::new(error, ProviderSessionState::Usable))
        })
    }
    fn close(&self, request: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            self.factory.close_calls.fetch_add(1, Ordering::SeqCst);
            self.factory
                .closed_backend_ids
                .lock()
                .unwrap()
                .push(self.instance_id);
            self.factory.close_requests.lock().unwrap().push(request);
            let now = self.factory.closing_now.fetch_add(1, Ordering::SeqCst) + 1;
            self.factory.most_closing.fetch_max(now, Ordering::SeqCst);
            let gate = self.factory.close_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            let stalled = {
                let mut left = self.factory.stalled_closes.lock().unwrap();
                let stalled = *left > 0;
                *left = left.saturating_sub(1);
                stalled
            };
            while stalled && !self.factory.closes_released.load(Ordering::SeqCst) {
                let released = self.factory.close_release.notified();
                tokio::pin!(released);
                released.as_mut().enable();
                if self.factory.closes_released.load(Ordering::SeqCst) {
                    break;
                }
                released.await;
            }
            if self.factory.slow_close.load(Ordering::SeqCst) {
                for _ in 0..8 {
                    tokio::task::yield_now().await;
                }
            }
            self.factory.closing_now.fetch_sub(1, Ordering::SeqCst);
            let report = self
                .factory
                .close_reports
                .lock()
                .unwrap()
                .pop_front()
                .or_else(|| {
                    self.factory
                        .close_failure
                        .lock()
                        .unwrap()
                        .clone()
                        .map(CleanupReport::unconfirmed)
                })
                .unwrap_or_else(|| CleanupReport::confirmed(CloseOutcome { forced: false }));
            self.factory.close_finished.notify_one();
            report
        })
    }
}
pub fn capabilities(image_input: bool) -> EffectiveCapabilities {
    capabilities_for_model(image_input, "test")
}
pub const LEVELLED_MODEL: &str = "levelled-model";
fn capabilities_for_model(image_input: bool, model_id: &str) -> EffectiveCapabilities {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: model_id.into(),
            display_name: "Test".into(),
            input: ModalitiesDto {
                text: true,
                image: image_input,
                audio: false,
            },
            image_input: image_input.then(|| ImageInputLimitsDto {
                media_types: vec!["image/png".into(), "image/jpeg".into()],
                max_encoded_bytes: 5_000_000,
                max_edge_px: 8000,
                many_images_max_edge_px: 2000,
                native_long_edge_px: 2576,
            }),
            output: text,
            tool_use: true,
            reasoning: (model_id == LEVELLED_MODEL).then(|| ReasoningDto {
                effort_levels: ["none", "low", "medium", "high"].map(String::from).into(),
            }),
            fast_mode: false,
            max_context_window_tokens: 100_000,
            max_output_tokens: 4096,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let input = Modalities::new(true, image_input, false).unwrap();
    let output = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(input, output, true, model_id == LEVELLED_MODEL, false),
            model.limits(),
        ),
        model.limits(),
    )
    .unwrap()
}

/// Read grants for tests about something else: every paired device holds a
/// Read grant on every conversation it asks about. It lists no set and takes
/// no change; a test of share grants uses the store's own table.
pub struct EveryConversationGranted;
impl crate::application::ShareGrants for EveryConversationGranted {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<crate::application::HeldGrant>> {
        Box::pin(async {
            Ok(Some(crate::application::HeldGrant {
                principal_id: nessa_auth::domain::PrincipalId::new("test-reader").unwrap(),
                person: None,
                capabilities: crate::domain::Capabilities::read(),
                policy_revision: 1,
            }))
        })
    }
    fn change(
        &self,
        _: crate::application::ShareGrantChange,
    ) -> ConversationFuture<'_, crate::application::ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn grants<'a>(
        &'a self,
        _: &'a ConversationId,
    ) -> ConversationFuture<'a, crate::application::ShareGrantList> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<crate::domain::ToolPolicy>> {
        Box::pin(async { Ok(None) })
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, crate::application::RevisionHold> {
        Box::pin(async { Ok(crate::application::RevisionHold::vacant()) })
    }
}

pub async fn grant_read(
    store: &crate::infrastructure::LocalConversationStore,
    id: &ConversationId,
    receiver: &str,
) {
    grant_as(store, id, receiver, crate::domain::ShareAccess::read()).await;
}

pub async fn grant_as(
    store: &crate::infrastructure::LocalConversationStore,
    id: &ConversationId,
    receiver: &str,
    access: crate::domain::ShareAccess,
) {
    let conversation = ConversationRepository::load(store, id)
        .await
        .unwrap()
        .expect("a conversation to share");
    let receipt = crate::application::ShareGrants::change(
        store,
        crate::application::ShareGrantChange {
            transition: crate::application::ShareGrantTransition::Grant(access),
            conversation_id: id.clone(),
            principal_id: Some(PrincipalId::new(format!("grantee-{receiver}")).unwrap()),
            receiver_id: Some(receiver.to_owned()),
            credential_id: nessa_auth::domain::CredentialId::new(format!("{receiver}-credential"))
                .unwrap(),
            expected_policy_revision: None,
            initiator: crate::application::ConversationCaller {
                organization_id: conversation.organization().clone(),
                principal_id: conversation.creation().creator().clone(),
                surface_id: "test".into(),
                action_id: uuid::Uuid::new_v4().to_string(),
                person: None,
            },
            at_ms: 1,
        },
    )
    .await
    .unwrap();
    assert!(receipt.applied);
}

/// A Comment grant and a Drive grant under a preset policy: every role
/// besides Read, for tests that each reads exactly as Read does (row J1).
pub fn roles_beyond_read() -> [crate::domain::ShareAccess; 2] {
    use crate::domain::{Capabilities, ShareAccess, ToolPolicy, ToolPreset};
    [
        ShareAccess::new(Capabilities::comment(), None).unwrap(),
        ShareAccess::new(
            Capabilities::drive(),
            Some(ToolPolicy::preset(ToolPreset::NoShell)),
        )
        .unwrap(),
    ]
}

// Custom repository payload deliberately violates safe destructor behavior.
// Production containment must not call external payload destructors.
struct ModePanicPayload;
impl Drop for ModePanicPayload {
    fn drop(&mut self) {
        panic!("mode panic payload destructor");
    }
}
fn mode_panic(payload_drop: bool, message: &'static str) -> ! {
    if payload_drop {
        std::panic::panic_any(ModePanicPayload);
    }
    panic!("{message}");
}

/// The checked-in conversation access policy, as composition builds it:
/// every service, store and passive read these tests build asks it, so they
/// exercise the rules the gateway runs. Validated once per test process.
fn checked_in_access_policy() -> &'static Arc<CedarConversationAccessPolicy> {
    static POLICY: std::sync::OnceLock<Arc<CedarConversationAccessPolicy>> =
        std::sync::OnceLock::new();
    POLICY.get_or_init(|| {
        Arc::new(
            CedarConversationAccessPolicy::new()
                .expect("the checked-in conversation access policy validates"),
        )
    })
}

/// [`checked_in_access_policy`], as a dependency is injected.
pub fn access_policy() -> Arc<dyn ConversationAccessPolicyEvaluator> {
    checked_in_access_policy().clone()
}

/// [`checked_in_access_policy`], borrowed for as long as the test runs.
pub fn access_policy_ref() -> &'static dyn ConversationAccessPolicyEvaluator {
    checked_in_access_policy().as_ref()
}

/// The checked-in access policy, counting what it is asked, until
/// [`Self::undecide`]: from then on it cannot decide anything, as an
/// evaluator whose bundle or entities failed answers.
#[derive(Default)]
pub struct ObservedPolicy {
    undecided: AtomicBool,
    asked: AtomicUsize,
}
impl ObservedPolicy {
    /// Answer every later ask `Deny(Unavailable)`.
    pub fn undecide(&self) {
        self.undecided.store(true, Ordering::SeqCst);
    }
    /// How many asks it has answered.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}
impl ConversationAccessPolicyEvaluator for ObservedPolicy {
    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.undecided.load(Ordering::SeqCst) {
            return AccessDecision::Deny(AccessDenial::Unavailable);
        }
        access_policy_ref().evaluate(ask)
    }
}

/// A paired catalogue reader signed in as `signed_in_as`, its entries
/// admitted by the checked-in access policy.
pub fn catalogue_entries(signed_in_as: &str) -> CatalogueEntryAccess {
    CatalogueEntryAccess::new(access_policy(), PrincipalId::new(signed_in_as).unwrap())
}

/// `text`, a path written from the root as on Unix (`/work/repo`), made
/// absolute on this system: on Windows it is on drive `C:`.
pub fn absolute(text: &str) -> String {
    if cfg!(windows) {
        format!("C:{text}")
    } else {
        text.to_owned()
    }
}

/// An [`absolute`] path as it was written, for a test double to match on.
pub fn unrooted(text: &str) -> &str {
    if cfg!(windows) {
        text.strip_prefix("C:").unwrap_or(text)
    } else {
        text
    }
}
#[cfg(unix)]
#[path = "channel_lookup_fixture.rs"]
pub mod channel_lookup;

/// Keeps every settings record; refuses each one once `failing` is set.
#[derive(Default)]
pub struct RecordingSettingsAudit {
    pub records: Mutex<Vec<crate::application::SettingsAuditRecord>>,
    pub failing: AtomicBool,
}
impl RecordingSettingsAudit {
    pub fn outcomes(&self) -> Vec<crate::application::SettingsOutcome> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.outcome.clone())
            .collect()
    }
}
impl crate::application::SettingsAudit for RecordingSettingsAudit {
    fn record(
        &self,
        record: crate::application::SettingsAuditRecord,
    ) -> ConversationFuture<'_, ()> {
        let failing = self.failing.load(std::sync::atomic::Ordering::SeqCst);
        if !failing {
            self.records.lock().unwrap().push(record);
        }
        Box::pin(async move {
            if failing {
                Err(crate::application::ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

pub fn bind_memory_artifacts(
    service: &crate::application::ConversationService,
) -> nessa_artifacts::application::ArtifactStore {
    let store = nessa_artifacts::application::ArtifactStore::new(
        std::sync::Arc::new(nessa_artifacts::infrastructure::MemoryRecords::default()),
        std::sync::Arc::new(nessa_artifacts::infrastructure::MemoryBytes::default()),
    );
    bind_artifact_store(service, store.clone());
    store
}

pub fn bind_artifact_store(
    service: &crate::application::ConversationService,
    store: nessa_artifacts::application::ArtifactStore,
) {
    use nessa_docs::application::{DocPorts, LiveDocs};
    use nessa_docs::infrastructure::{ArtifactVersions, WallClock, YrsMerge};
    use nessa_docs::stand_ins::{MemoryAccess, MemoryDocLog};
    use std::sync::Arc;
    service.bind_live_docs(Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(ArtifactVersions::new(store.clone())),
        access: Arc::new(MemoryAccess::default()),
        clock: Arc::new(WallClock),
        document_bytes: crate::application::MAX_DOCUMENT_BYTES,
    })));
    service.bind_artifacts(store, [0xaa; 16]);
}

pub async fn publish_named(
    store: &nessa_artifacts::application::ArtifactStore,
    record: &crate::domain::Conversation,
    id: u8,
) {
    use nessa_agent_ports::agent_execution::{
        permissions::ActionContext,
        sessions::{ArtifactId, ArtifactName, ArtifactSource},
    };
    use nessa_artifacts::application::{
        ArtifactOwner, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
    };
    store
        .write(
            vec![id],
            ArtifactWrite {
                target: WriteTarget::Named {
                    conversation: record.id().clone(),
                    owner: ArtifactOwner {
                        owner: record.owner().clone(),
                        app: record.app_namespace().clone(),
                    },
                    name: ArtifactName::new(format!("file-{id}.txt")).unwrap(),
                    fresh: ArtifactId::from_bytes([id; 16]),
                    project: None,
                },
                ask: VersionAsk::Publish,
                request: None,
                version: VersionDraft {
                    media_type: nessa_agent_domain::common::value_objects::MediaType::parse(
                        "text/plain",
                    )
                    .unwrap(),
                    source: ArtifactSource::Person,
                    author: ActionContext::new("person", "panel", "publish").unwrap(),
                    contributors: Vec::new(),
                    recorded_at_ms: u64::from(id),
                },
            },
        )
        .await
        .unwrap();
}
