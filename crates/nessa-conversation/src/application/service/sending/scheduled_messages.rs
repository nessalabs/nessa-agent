pub const FENCE_LEASE_MS: u64 = 30_000;

pub const FENCE_RENEW_EVERY_MS: u64 = 10_000;

pub const SCHEDULE_RETRY_MS: u64 = 1_000;

pub const CATCH_UP_RETRY_MAX_MS: u64 = 60_000;

const SCHEDULE_LOOK_AGAIN_MS: u64 = 30_000;

pub const FENCE_RENEW_RETRY_MS: u64 = 1_000;

const MAX_RETRY_MAP_ENTRIES: usize = 4_096;

use super::super::records::SelectionHeld;
use super::super::{
    sending::mutation::SubmissionPermit, ConversationCaller, ConversationError, ConversationId,
    ConversationService,
};
use crate::application::usage_limit_policy::{
    UsageLimitPreferenceDecision, UsageLimitPreferenceFacts,
};
use crate::application::{ConversationFuture, Reader};
use crate::domain::{ContinuationCause, ContinuationPlan};
use crate::timer::clock;
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, GrantInitiator, Initiation, Initiator, ToolChecking,
};
use nessa_agent_engine::agent_execution::commands::MutationCoordinator;
use nessa_agent_ports::agent_execution::commands::{
    CreationFuture, CreationInitializationFailure, CreationStorage, MutationBinding,
    MutationFailure, MutationOperation, MutationOutcome, MutationPlan, MutationReceipt,
    MutationStage, MutationTarget,
};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::application::ports::Clock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionChange {
    Model,
    Agent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRequest<'a> {
    pub change: SelectionChange,
    pub id: &'a str,
}

impl SelectionChange {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Agent => "agent",
        }
    }
    fn refusal_plan(self) -> MutationPlan {
        match self {
            Self::Agent => MutationPlan::AgentChanged,
            Self::Model => MutationPlan::ModelChanged,
        }
    }
    pub fn cause(self) -> ContinuationCause {
        match self {
            Self::Model => ContinuationCause::ModelChanged,
            Self::Agent => ContinuationCause::AgentChanged,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleActor {
    pub person: bool,
    pub organization_id: Option<String>,
    pub principal_id: Option<String>,
    pub surface_id: Option<String>,
    pub action_id: Option<String>,
}

impl ScheduleActor {
    pub fn system() -> Self {
        Self {
            person: false,
            organization_id: None,
            principal_id: None,
            surface_id: None,
            action_id: None,
        }
    }

    pub fn person(caller: &ConversationCaller) -> Self {
        Self {
            person: true,
            organization_id: Some(caller.organization_id.as_str().to_owned()),
            principal_id: Some(caller.principal_id.as_str().to_owned()),
            surface_id: Some(caller.surface_id.clone()),
            action_id: Some(caller.action_id.clone()),
        }
    }

    pub fn model_request(request: &crate::application::ConversationModelRequest) -> Self {
        Self {
            person: true,
            organization_id: Some(request.organization_id.as_str().to_owned()),
            principal_id: Some(request.initiator_principal_id.as_str().to_owned()),
            surface_id: Some(request.initiator_surface_id.clone()),
            action_id: Some(request.request_id.clone()),
        }
    }

    pub fn kind(&self) -> &'static str {
        if self.person {
            "person"
        } else {
            "system"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledCommandEvidence {
    actor: ActionContext,
    fingerprint: [u8; 32],
}

impl ScheduledCommandEvidence {
    pub fn capture(
        execution: &str,
        principal: &str,
        surface: &str,
        prompt: &str,
    ) -> Result<Self, ConversationError> {
        let fingerprint = super::mutation::submission_fingerprint(
            execution,
            &super::super::SubmittedMessage {
                uploads: Vec::new(),
                text: prompt.into(),
                ..Default::default()
            },
            super::super::SubmissionMode::Queue,
        )?;
        Self::restore(execution, principal, surface, fingerprint)
    }

    pub fn restore(
        execution: &str,
        principal: &str,
        surface: &str,
        fingerprint: [u8; 32],
    ) -> Result<Self, ConversationError> {
        let actor = ActionContext::new(principal, surface, execution)
            .map_err(|_| ConversationError::InvalidInput)?;
        Ok(Self { actor, fingerprint })
    }

    pub fn principal(&self) -> &str {
        self.actor.principal_id()
    }
    pub fn surface(&self) -> &str {
        self.actor.surface_id()
    }
    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    pub(in crate::application::service) fn binding(
        &self,
        id: &ConversationId,
        execution: &str,
    ) -> Result<MutationBinding, ConversationError> {
        if self.actor.request_id() != execution {
            return Err(ConversationError::InvalidInput);
        }
        MutationBinding::new(
            self.actor.clone(),
            MutationOperation::Submit,
            super::super::conversation_session(id),
            execution,
            self.fingerprint,
        )
        .map_err(|_| ConversationError::InvalidInput)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuation {
    Coming,
    Sent(String),
    NotComing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledMessage {
    pub command_evidence: Option<ScheduledCommandEvidence>,
    pub conversation: String,
    pub causal_execution: String,
    pub execution_id: String,
    pub due_at_ms: u64,
    pub delivering: bool,
    pub agent: String,
    pub model: String,
    pub prompt: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub action_id: String,
    pub initiation: String,
    pub grant_id: Option<String>,
    pub policy_revision: Option<u64>,
    pub tools_checked: bool,
    pub retry_failures: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconcileRetry {
    pub conversation: String,
    pub failures: u32,
    pub retry_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryGeneration {
    pub incarnation: String,
    pub position: u64,
    pub generation: u64,
}

const SELECTION_CLAIM_ATTEMPTS: u32 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanToken {
    pub history: HistoryGeneration,
    pub preference_revision: u64,
    pub agent: String,
    pub model: String,
}

#[derive(Clone, Debug)]
pub struct ScheduleDraft {
    pub conversation: String,
    pub causal_execution: String,
    pub execution_id: String,
    pub due_at_ms: u64,
    pub cause: ContinuationCause,
    pub actor: ScheduleActor,
    pub agent: String,
    pub model: String,
    pub prompt: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub action_id: String,
    pub initiation: String,
    pub grant_id: Option<String>,
    pub policy_revision: Option<u64>,
    pub tools_checked: bool,
    pub preference_revision: u64,
    pub history: HistoryGeneration,
}

impl ScheduleDraft {
    pub fn token(&self) -> PlanToken {
        PlanToken {
            history: self.history.clone(),
            preference_revision: self.preference_revision,
            agent: self.agent.clone(),
            model: self.model.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleSettlement {
    Delivered,
    Refused,
    Unconfirmed,
}

impl ScheduleSettlement {
    pub fn status(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Refused => "refused",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreferenceReading {
    pub enabled: bool,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsettledEnable {
    pub revision: u64,
    pub installed_request: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimitSnapshot {
    pub enabled: bool,
    pub open: Option<ScheduledMessage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreferenceUpdate {
    Stored(bool),
    Refused { policies: Vec<String> },
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedPreference {
    pub update: PreferenceUpdate,
    pub revision: u64,
    pub installed_enable: bool,
    pub replayed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreferenceCommandReceipt {
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub enabled: bool,
    pub outcome: PreferenceCommandOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreferenceCommandOutcome {
    Stored(bool),
    Refused { policies: Vec<String> },
    Failed,
    Pending,
}

pub trait ScheduledMessageStore: Send + Sync {
    fn preference(&self) -> ConversationFuture<'_, PreferenceReading>;
    fn set_preference(
        &self,
        enabled: bool,
        actor: ScheduleActor,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn open(&self, conversation: &str) -> ConversationFuture<'_, Option<ScheduledMessage>>;
    fn command_evidence(
        &self,
        conversation: &str,
        execution: &str,
    ) -> ConversationFuture<'_, Option<ScheduledCommandEvidence>>;
    fn accept(
        &self,
        draft: ScheduleDraft,
        at_ms: u64,
    ) -> ConversationFuture<'_, Option<ScheduledMessage>>;
    fn move_due(
        &self,
        conversation: &str,
        causal_execution: &str,
        due_at_ms: u64,
        token: &PlanToken,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn defer_claim(
        &self,
        conversation: &str,
        causal_execution: &str,
        due_at_ms: u64,
        token: &PlanToken,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn cancel_open(
        &self,
        conversation: &str,
        cause: ContinuationCause,
        actor: ScheduleActor,
        token: &PlanToken,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn claim_due(&self, now_ms: u64, limit: usize)
        -> ConversationFuture<'_, Vec<ScheduledMessage>>;
    fn next_due(&self, now_ms: u64) -> ConversationFuture<'_, Option<u64>>;
    fn begin_submit(&self, execution_id: &str, now_ms: u64) -> ConversationFuture<'_, bool>;
    fn defer_submit(
        &self,
        execution_id: &str,
        failures: u32,
        retry_at_ms: u64,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn renew_fence(&self, execution_id: &str, now_ms: u64) -> ConversationFuture<'_, bool>;
    fn release_submit(&self, execution_id: &str) -> ConversationFuture<'_, ()>;
    fn continued_from(
        &self,
        conversation: &str,
        execution: &str,
    ) -> ConversationFuture<'_, Option<String>>;
    fn continuation(
        &self,
        conversation: &str,
        causal_execution: &str,
    ) -> ConversationFuture<'_, Option<Continuation>>;
    fn history_generation(&self, conversation: &str) -> ConversationFuture<'_, u64> {
        let _ = conversation;
        Box::pin(async { Ok(0) })
    }
    fn invalidate_usage_limit(
        &self,
        request: SelectionRequest<'_>,
        conversation: &str,
        causal_execution: Option<&str>,
        token: &PlanToken,
        actor: ScheduleActor,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn selection_invalidation_causal(
        &self,
        request: SelectionRequest<'_>,
        conversation: &str,
    ) -> ConversationFuture<'_, Option<String>>;
    fn invalidated_selection(
        &self,
        execution_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionChange>>;
    fn note_history(
        &self,
        conversation: &str,
        token: &PlanToken,
        dismiss_open: bool,
        actor: ScheduleActor,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool> {
        let _ = (conversation, token, dismiss_open, actor, at_ms);
        Box::pin(async { Ok(true) })
    }
    fn fail_preference_command(&self, request_id: &str) -> ConversationFuture<'_, ()> {
        let _ = request_id;
        Box::pin(async { Ok(()) })
    }
    fn complete_preference_command(&self, request_id: &str) -> ConversationFuture<'_, bool> {
        let _ = request_id;
        Box::pin(async { Ok(true) })
    }
    fn unsettled_enable(&self) -> ConversationFuture<'_, Option<UnsettledEnable>> {
        Box::pin(async { Ok(None) })
    }
    fn preference_command(
        &self,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<PreferenceCommandReceipt>> {
        let _ = request_id;
        Box::pin(async { Ok(None) })
    }
    fn usage_limit_snapshot(
        &self,
        conversation: &str,
    ) -> ConversationFuture<'_, UsageLimitSnapshot> {
        let conversation = conversation.to_owned();
        Box::pin(async move {
            let reading = self.preference().await?;
            if !reading.enabled {
                return Ok(UsageLimitSnapshot {
                    enabled: false,
                    open: None,
                });
            }
            Ok(UsageLimitSnapshot {
                enabled: true,
                open: self.open(&conversation).await?,
            })
        })
    }
    fn record_preference_decision(
        &self,
        allowed: bool,
        enabled: bool,
        policies: &[String],
        actor: ScheduleActor,
        at_ms: u64,
    ) -> ConversationFuture<'_, RecordedPreference>;
    fn settle_installed_preference(&self, revision: u64) -> ConversationFuture<'_, bool>;
    fn revert_installed_preference(
        &self,
        revision: u64,
        actor: ScheduleActor,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool>;
    fn status(&self, execution_id: &str) -> ConversationFuture<'_, Option<String>>;
    fn record_outcome(
        &self,
        execution_id: &str,
        outcome: ScheduleSettlement,
        cause: &str,
        at_ms: u64,
    ) -> ConversationFuture<'_, ()>;
    fn erase_conversation(&self, conversation: &str, at_ms: u64) -> ConversationFuture<'_, ()>;
    fn note_reconcile_retry(
        &self,
        conversation: &str,
        failures: u32,
        retry_at_ms: u64,
    ) -> ConversationFuture<'_, ()>;
    fn clear_reconcile_retry(&self, conversation: &str) -> ConversationFuture<'_, ()>;
    fn reconcile_retries(&self) -> ConversationFuture<'_, Vec<ReconcileRetry>>;
}

fn replay_preference_command(
    saved: &PreferenceCommandReceipt,
    enabled: bool,
    caller: &ConversationCaller,
) -> Result<PreferenceUpdate, ConversationError> {
    if saved.organization_id != caller.organization_id.as_str()
        || saved.principal_id != caller.principal_id.as_str()
        || saved.surface_id != caller.surface_id
        || saved.enabled != enabled
    {
        return Err(ConversationError::RequestConflict);
    }
    match &saved.outcome {
        PreferenceCommandOutcome::Stored(value) => Ok(PreferenceUpdate::Stored(*value)),
        PreferenceCommandOutcome::Refused { policies } => Ok(PreferenceUpdate::Refused {
            policies: policies.clone(),
        }),
        PreferenceCommandOutcome::Failed | PreferenceCommandOutcome::Pending => {
            Err(ConversationError::Unavailable)
        }
    }
}

impl ConversationService {
    pub(in crate::application::service) fn credential_devices(
        &self,
    ) -> Option<Arc<dyn nessa_auth_pairing::application::pairing::CredentialDeviceSource>> {
        self.inner.sending.credential_devices.clone()
    }

    pub(in crate::application::service) fn scheduled_messages(
        &self,
    ) -> Option<Arc<dyn ScheduledMessageStore>> {
        self.inner.sending.scheduled_messages.clone()
    }

    pub async fn usage_limit_auto_continue(&self) -> Result<bool, ConversationError> {
        match self.scheduled_messages() {
            Some(store) => Ok(store.preference().await?.enabled),
            None => Ok(false),
        }
    }

    pub async fn usage_limit_snapshot(
        &self,
        conversation: &ConversationId,
    ) -> Result<UsageLimitSnapshot, ConversationError> {
        let Some(store) = self.scheduled_messages() else {
            return Ok(UsageLimitSnapshot {
                enabled: false,
                open: None,
            });
        };
        store.usage_limit_snapshot(&conversation.to_string()).await
    }

    pub async fn set_usage_limit_auto_continue(
        &self,
        enabled: bool,
        caller: ConversationCaller,
        facts: UsageLimitPreferenceFacts,
    ) -> Result<PreferenceUpdate, ConversationError> {
        caller.actor()?;
        if caller.organization_id.as_str() != facts.organization_id
            || caller.principal_id.as_str() != facts.principal_id
        {
            return Err(ConversationError::Unavailable);
        }
        let Some(store) = self.scheduled_messages() else {
            return Err(ConversationError::Unavailable);
        };
        let Some(policy) = self.inner.sending.preference_policy.clone() else {
            return Err(ConversationError::Unavailable);
        };
        if let Some(saved) = store.preference_command(&caller.action_id).await? {
            if matches!(saved.outcome, PreferenceCommandOutcome::Pending) {
                return self
                    .resume_pending_preference(&store, enabled, &caller, &saved)
                    .await;
            }
            return replay_preference_command(&saved, enabled, &caller);
        }
        let decision = policy
            .evaluate(&facts)
            .map_err(|_| ConversationError::Unavailable)?;
        let (allowed, policies) = match decision {
            UsageLimitPreferenceDecision::Allow { policies } => (true, policies),
            UsageLimitPreferenceDecision::Deny { policies } => (false, policies),
        };
        let at_ms = self.inner.clock.unix_milliseconds();
        let recorded = store
            .record_preference_decision(
                allowed,
                enabled,
                &policies,
                ScheduleActor::person(&caller),
                at_ms,
            )
            .await?;
        match recorded.update {
            PreferenceUpdate::Refused { .. } => Ok(recorded.update),
            PreferenceUpdate::Pending => {
                let Some(saved) = store.preference_command(&caller.action_id).await? else {
                    return Err(ConversationError::Unavailable);
                };
                self.resume_pending_preference(&store, enabled, &caller, &saved)
                    .await
            }
            PreferenceUpdate::Stored(false) => {
                if !recorded.replayed {
                    self.publish_preference(&[]);
                }
                Ok(PreferenceUpdate::Stored(false))
            }
            PreferenceUpdate::Stored(true) => {
                if recorded.replayed {
                    return Ok(PreferenceUpdate::Stored(true));
                }
                self.finish_enable_scan(
                    &store,
                    &caller,
                    recorded.revision,
                    recorded.installed_enable,
                )
                .await
            }
        }
    }

    async fn resume_pending_preference(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        enabled: bool,
        caller: &ConversationCaller,
        saved: &PreferenceCommandReceipt,
    ) -> Result<PreferenceUpdate, ConversationError> {
        if saved.organization_id != caller.organization_id.as_str()
            || saved.principal_id != caller.principal_id.as_str()
            || saved.surface_id != caller.surface_id
            || saved.enabled != enabled
        {
            return Err(ConversationError::RequestConflict);
        }
        let reading = store.preference().await?;
        if !reading.enabled {
            store.fail_preference_command(&caller.action_id).await?;
            return Err(ConversationError::Unavailable);
        }
        let unsettled = store.unsettled_enable().await?;
        let installed = unsettled
            .as_ref()
            .is_some_and(|row| row.installed_request == caller.action_id);
        let revision = match &unsettled {
            Some(row) if installed => row.revision,
            _ => reading.revision,
        };
        self.finish_enable_scan(store, caller, revision, installed)
            .await
    }

    async fn finish_enable_scan(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        caller: &ConversationCaller,
        revision: u64,
        installed_enable: bool,
    ) -> Result<PreferenceUpdate, ConversationError> {
        let mut visited = Vec::new();
        if let Err(error) = self
            .schedule_every_owner(store, true, ScheduleActor::person(caller), &mut visited)
            .await
        {
            if installed_enable {
                let now = self.inner.clock.unix_milliseconds();
                match store
                    .revert_installed_preference(revision, ScheduleActor::system(), now)
                    .await
                {
                    Err(revert_error) => {
                        self.publish_preference(&visited);
                        return Err(revert_error);
                    }
                    Ok(true) => {
                        self.publish_preference(&visited);
                        return Err(error);
                    }
                    Ok(false) => {
                        store.fail_preference_command(&caller.action_id).await?;
                    }
                }
            } else {
                store.fail_preference_command(&caller.action_id).await?;
            }
            self.publish_preference(&visited);
            return Err(error);
        }
        if !store.settle_installed_preference(revision).await? {
            store.fail_preference_command(&caller.action_id).await?;
            self.publish_preference(&visited);
            return Err(ConversationError::Unavailable);
        }
        if !store.complete_preference_command(&caller.action_id).await? {
            self.publish_preference(&visited);
            return Err(ConversationError::Unavailable);
        }
        self.publish_preference(&visited);
        Ok(PreferenceUpdate::Stored(true))
    }

    fn publish_preference(&self, visited: &[ConversationId]) {
        self.inner.live_changes.publish_followed();
        for id in visited {
            self.inner.live_changes.publish(id);
        }
        self.inner.sending.schedule_wakeup.notify_waiters();
    }

    pub async fn invalidate_selection_usage_limit(
        &self,
        change: SelectionChange,
        id: &ConversationId,
        request_id: &str,
        actor: ScheduleActor,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.scheduled_messages() else {
            return Ok(());
        };
        let request = SelectionRequest {
            change,
            id: request_id,
        };
        let conversation = id.to_string();
        let mut attempts = 0;
        while store
            .selection_invalidation_causal(request, &conversation)
            .await?
            .is_none()
        {
            attempts += 1;
            let generation = store.history_generation(&conversation).await?;
            let (history, agent, model, causal) = match self.usage_limit_facts(id).await? {
                Some(facts) => (
                    facts.history,
                    facts.agent,
                    facts.model,
                    facts.observed.map(|limit| limit.causal_execution),
                ),
                None => {
                    let record = super::super::load_conversation(self.inner.metadata.as_ref(), id)
                        .await?
                        .ok_or(ConversationError::NotFound)?;
                    (
                        HistoryGeneration {
                            incarnation: String::new(),
                            position: 0,
                            generation,
                        },
                        record
                            .agent()
                            .map(|agent| agent.name().to_owned())
                            .unwrap_or_default(),
                        record.model().as_str().to_owned(),
                        None,
                    )
                }
            };
            let history = HistoryGeneration {
                generation,
                ..history
            };
            let standing = store.preference().await?;
            let token = PlanToken {
                history,
                preference_revision: standing.revision,
                agent,
                model,
            };
            let claimed = store
                .invalidate_usage_limit(
                    request,
                    &conversation,
                    causal.as_deref(),
                    &token,
                    actor.clone(),
                    self.inner.clock.unix_milliseconds(),
                )
                .await?;
            if claimed {
                break;
            }
            if attempts >= SELECTION_CLAIM_ATTEMPTS {
                return Err(match change {
                    SelectionChange::Model => ConversationError::ModelChangeUncertain,
                    SelectionChange::Agent => ConversationError::RequestConflict,
                });
            }
        }
        if let Some(row) = store.open(&conversation).await? {
            if store.status(&row.execution_id).await?.as_deref() == Some("submitting")
                && store
                    .selection_invalidation_causal(request, &conversation)
                    .await?
                    .as_deref()
                    == Some(row.causal_execution.as_str())
            {
                let commands = self.commands().ok_or(ConversationError::Unavailable)?;
                let binding = scheduled_submit_binding(id, &row)?;
                let plan = change.refusal_plan();
                match MutationCoordinator::new(commands)
                    .execute(binding, Arc::new(CancelUnattemptedSubmission(plan)))
                    .await
                {
                    Ok(_) | Err(MutationFailure::Interrupted(_)) => {}
                    Err(_) => return Err(ConversationError::Unavailable),
                }
            }
        }
        Ok(())
    }

    pub async fn reconcile_usage_limit_schedule(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.scheduled_messages() else {
            return Ok(());
        };
        self.apply_usage_limit_plan(id, &store, false, ScheduleActor::system())
            .await
    }

    pub(in crate::application::service) async fn awaits_continuation(
        &self,
        id: &ConversationId,
    ) -> bool {
        let Some(store) = self.scheduled_messages() else {
            return false;
        };
        let conversation = id.to_string();
        match store.usage_limit_snapshot(&conversation).await {
            Ok(snapshot) if !snapshot.enabled => return false,
            Ok(snapshot) if snapshot.open.is_some() => return true,
            Ok(_) => {}
            Err(_) => return true,
        }
        self.reconcile_usage_limit_schedule(id).await.is_err()
            || store
                .open(&conversation)
                .await
                .map_or(true, |open| open.is_some())
    }

    pub(in crate::application::service) async fn continuation_of(
        &self,
        id: &ConversationId,
        execution: &str,
    ) -> Result<Continuation, ConversationError> {
        let Some(store) = self.scheduled_messages() else {
            return Ok(Continuation::NotComing);
        };
        let conversation = id.to_string();
        if let Some(found) = store.continuation(&conversation, execution).await? {
            return Ok(found);
        }
        if !store.preference().await?.enabled {
            return Ok(Continuation::NotComing);
        }
        self.reconcile_usage_limit_schedule(id).await?;
        let planned = store.continuation(&conversation, execution).await?;
        Ok(planned.unwrap_or(Continuation::NotComing))
    }

    pub async fn consider_usage_limit(
        &self,
        id: &ConversationId,
        enabled_by_person: bool,
        actor: ScheduleActor,
    ) {
        let Some(store) = self.scheduled_messages() else {
            return;
        };
        let conversation = id.to_string();
        if let Err(error) = self
            .apply_usage_limit_plan(id, &store, enabled_by_person, actor)
            .await
        {
            let wait = self.note_reconcile_failure(&store, &conversation).await;
            tracing::warn!(
                conversation_id = %id,
                %error,
                retry_ms = wait,
                "a usage-limit continuation could not be scheduled"
            );
        } else {
            self.forget_reconcile_debt(&store, &conversation).await;
        }
    }

    async fn note_reconcile_failure(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        conversation: &str,
    ) -> u64 {
        let now = self.inner.clock.unix_milliseconds();
        let previous = self.reconcile_failure_count(store, conversation).await;
        let (failures, retry_at) = next_attempt(now, previous);
        let wait = retry_at.saturating_sub(now);
        if store
            .note_reconcile_retry(conversation, failures, retry_at)
            .await
            .is_ok()
        {
            self.forget_memory_reconcile(conversation);
        } else {
            self.remember_reconcile_retry(conversation, failures, retry_at);
        }
        self.inner.sending.schedule_wakeup.notify_waiters();
        wait
    }

    async fn forget_reconcile_debt(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        conversation: &str,
    ) {
        if store.clear_reconcile_retry(conversation).await.is_err() {
            tracing::warn!(
                conversation,
                "a committed usage-limit plan could not clear its retry"
            );
        }
        self.forget_memory_reconcile(conversation);
    }

    async fn reconcile_failure_count(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        conversation: &str,
    ) -> u32 {
        let mut failures = 0;
        if let Ok(rows) = store.reconcile_retries().await {
            if let Some(row) = rows
                .into_iter()
                .find(|row| row.conversation == conversation)
            {
                failures = row.failures;
            }
        }
        failures.max(
            self.memory_reconcile(conversation)
                .map(|(failures, _)| failures)
                .unwrap_or(0),
        )
    }

    fn memory_reconcile(&self, conversation: &str) -> Option<(u32, u64)> {
        self.inner
            .sending
            .reconcile_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(conversation)
            .copied()
    }

    fn memory_reconcile_debts(&self) -> Vec<ReconcileRetry> {
        self.inner
            .sending
            .reconcile_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(conversation, (failures, retry_at_ms))| ReconcileRetry {
                conversation: conversation.clone(),
                failures: *failures,
                retry_at_ms: *retry_at_ms,
            })
            .collect()
    }

    fn remember_reconcile_retry(&self, conversation: &str, failures: u32, retry_at_ms: u64) {
        let mut map = self
            .inner
            .sending
            .reconcile_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !map.contains_key(conversation) && map.len() >= MAX_RETRY_MAP_ENTRIES {
            if let Some(oldest) = map
                .iter()
                .min_by_key(|(_, (_, retry_at))| *retry_at)
                .map(|(key, _)| key.clone())
            {
                map.remove(&oldest);
            }
        }
        map.insert(conversation.to_owned(), (failures, retry_at_ms));
    }

    pub(in crate::application::service) fn forget_memory_reconcile(&self, conversation: &str) {
        self.inner
            .sending
            .reconcile_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(conversation);
    }

    fn submit_retries(&self) -> Vec<(String, u64)> {
        self.inner
            .sending
            .submit_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(execution_id, (_, retry_at_ms))| (execution_id.clone(), *retry_at_ms))
            .collect()
    }

    fn submit_retry_failures(&self, execution_id: &str) -> u32 {
        self.inner
            .sending
            .submit_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(execution_id)
            .map(|(failures, _)| *failures)
            .unwrap_or(0)
    }

    fn submit_wait_remaining(&self, execution_id: &str) -> Option<u64> {
        let now = self.inner.clock.unix_milliseconds();
        self.inner
            .sending
            .submit_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(execution_id)
            .filter(|(_, retry_at)| *retry_at > now)
            .map(|(_, retry_at)| retry_at - now)
    }

    fn remember_submit_retry(&self, execution_id: &str, failures: u32, retry_at_ms: u64) {
        let mut map = self
            .inner
            .sending
            .submit_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !map.contains_key(execution_id) && map.len() >= MAX_RETRY_MAP_ENTRIES {
            if let Some(oldest) = map
                .iter()
                .min_by_key(|(_, (_, retry_at))| *retry_at)
                .map(|(key, _)| key.clone())
            {
                map.remove(&oldest);
            }
        }
        map.insert(execution_id.to_owned(), (failures, retry_at_ms));
    }

    fn forget_submit_retry(&self, execution_id: &str) {
        self.inner
            .sending
            .submit_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(execution_id);
    }

    async fn retire_finished_submit_retries(&self, store: &Arc<dyn ScheduledMessageStore>) {
        for (execution_id, _) in self.submit_retries() {
            match store.status(&execution_id).await {
                Ok(Some(status)) if status == "delivering" || status == "submitting" => {}
                Ok(_) => self.forget_submit_retry(&execution_id),
                Err(error) => {
                    tracing::warn!(
                        %execution_id,
                        %error,
                        "a scheduled submit retry could not be read; the attempt stays"
                    );
                }
            }
        }
    }

    fn note_uncommitted_submit(&self, row: &ScheduledMessage) -> u64 {
        let now = self.inner.clock.unix_milliseconds();
        let previous = row
            .retry_failures
            .max(self.submit_retry_failures(&row.execution_id));
        let (failures, retry_at) = next_attempt(now, previous);
        self.remember_submit_retry(&row.execution_id, failures, retry_at);
        retry_at.saturating_sub(now)
    }

    async fn reconcile_wait_remaining(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        conversation: &str,
    ) -> Option<u64> {
        let now = self.inner.clock.unix_milliseconds();
        let mut retry_at = self
            .memory_reconcile(conversation)
            .map(|(_, retry_at)| retry_at)
            .filter(|retry_at| *retry_at > now);
        if let Ok(rows) = store.reconcile_retries().await {
            if let Some(row) = rows
                .into_iter()
                .find(|row| row.conversation == conversation)
            {
                if row.retry_at_ms > now {
                    retry_at = Some(retry_at.map_or(row.retry_at_ms, |at| at.max(row.retry_at_ms)));
                }
            }
        }
        retry_at.map(|retry_at| retry_at - now)
    }

    async fn soonest_reconcile_hold(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        now: u64,
    ) -> Option<u64> {
        let mut soonest = None;
        match store.reconcile_retries().await {
            Ok(rows) => {
                for row in rows {
                    soonest = sooner_hold(soonest, row.retry_at_ms, now);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "usage-limit reconcile debts could not be read");
                soonest = Some(SCHEDULE_RETRY_MS);
            }
        }
        for owed in self.memory_reconcile_debts() {
            soonest = sooner_hold(soonest, owed.retry_at_ms, now);
        }
        for (_, retry_at) in self.submit_retries() {
            soonest = sooner_hold(soonest, retry_at, now);
        }
        soonest
    }

    async fn retry_due_reconciles(&self) -> Option<u64> {
        let store = self.scheduled_messages()?;
        let now = self.inner.clock.unix_milliseconds();
        let (mut debts, durable_failed) = match store.reconcile_retries().await {
            Ok(rows) => (rows, false),
            Err(error) => {
                tracing::warn!(%error, "usage-limit reconcile debts could not be read");
                (Vec::new(), true)
            }
        };
        for owed in self.memory_reconcile_debts() {
            if let Some(existing) = debts
                .iter_mut()
                .find(|row| row.conversation == owed.conversation)
            {
                if owed.retry_at_ms >= existing.retry_at_ms {
                    existing.failures = existing.failures.max(owed.failures);
                    existing.retry_at_ms = owed.retry_at_ms;
                }
            } else {
                debts.push(owed);
            }
        }
        let mut soonest = durable_failed.then_some(SCHEDULE_RETRY_MS);
        for debt in debts {
            if debt.retry_at_ms > now {
                let wait = debt.retry_at_ms - now;
                soonest = Some(soonest.map_or(wait, |current| current.min(wait)));
                continue;
            }
            let Ok(id) = ConversationId::new(&debt.conversation) else {
                self.forget_reconcile_debt(&store, &debt.conversation).await;
                continue;
            };
            match self
                .apply_usage_limit_plan(&id, &store, false, ScheduleActor::system())
                .await
            {
                Ok(()) => {
                    if store
                        .clear_reconcile_retry(&debt.conversation)
                        .await
                        .is_err()
                    {
                        soonest =
                            Some(soonest.map_or(SCHEDULE_RETRY_MS, |current| {
                                current.min(SCHEDULE_RETRY_MS)
                            }));
                    }
                    self.forget_memory_reconcile(&debt.conversation);
                }
                Err(error) => {
                    let wait = self
                        .note_reconcile_failure(&store, &debt.conversation)
                        .await;
                    soonest = Some(soonest.map_or(wait, |current| current.min(wait)));
                    tracing::warn!(
                        conversation = %debt.conversation,
                        %error,
                        retry_ms = wait,
                        "a usage-limit continuation will be planned again"
                    );
                }
            }
        }
        soonest
    }

    async fn apply_usage_limit_plan(
        &self,
        id: &ConversationId,
        store: &Arc<dyn ScheduledMessageStore>,
        enabled_by_person: bool,
        actor: ScheduleActor,
    ) -> Result<(), ConversationError> {
        let generation = store.history_generation(&id.to_string()).await?;
        let Some(mut facts) = self.usage_limit_facts(id).await? else {
            return Ok(());
        };
        if !facts.history.incarnation.is_empty() {
            facts.history.generation = generation;
        }
        let standing = store.preference().await?;
        let open = store.open(&id.to_string()).await?;
        let open_view = open.as_ref().map(|row| crate::domain::OpenContinuation {
            causal_execution: row.causal_execution.clone(),
            due_at_ms: row.due_at_ms,
            delivering: row.delivering,
            agent: row.agent.clone(),
            model: row.model.clone(),
        });
        let now_ms = self.inner.clock.unix_milliseconds();
        let token = PlanToken {
            history: facts.history.clone(),
            preference_revision: standing.revision,
            agent: facts.agent.clone(),
            model: facts.model.clone(),
        };
        let decided = crate::domain::plan_continuation(
            standing.enabled,
            now_ms,
            &facts.agent,
            &facts.model,
            facts.observed.as_ref(),
            open_view.as_ref(),
            enabled_by_person,
        );
        match decided {
            ContinuationPlan::Hold => {
                if !token.history.incarnation.is_empty() {
                    store
                        .note_history(
                            &facts.conversation,
                            &token,
                            open.is_none(),
                            actor.clone(),
                            now_ms,
                        )
                        .await?;
                }
            }
            ContinuationPlan::Accept { due_at_ms, cause } => {
                self.accept_usage_limit(store, &facts, due_at_ms, cause, actor, standing)
                    .await?;
            }
            ContinuationPlan::MoveDue { due_at_ms } => {
                store
                    .move_due(
                        &id.to_string(),
                        &facts_causal(&facts),
                        due_at_ms,
                        &token,
                        now_ms,
                    )
                    .await?;
            }
            ContinuationPlan::Defer { due_at_ms } => {
                store
                    .defer_claim(
                        &id.to_string(),
                        &facts_causal(&facts),
                        due_at_ms,
                        &token,
                        now_ms,
                    )
                    .await?;
            }
            ContinuationPlan::Cancel { cause } => {
                store
                    .cancel_open(&id.to_string(), cause, actor, &token, now_ms)
                    .await?;
            }
            ContinuationPlan::Switch {
                due_at_ms, cause, ..
            } => {
                self.accept_usage_limit(store, &facts, due_at_ms, cause, actor, standing)
                    .await?;
            }
        }
        if !matches!(decided, ContinuationPlan::Hold) {
            self.inner.sending.schedule_wakeup.notify_waiters();
            self.inner.live_changes.publish(id);
        }
        Ok(())
    }

    async fn accept_usage_limit(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        facts: &UsageLimitFacts,
        due_at_ms: u64,
        cause: ContinuationCause,
        actor: ScheduleActor,
        standing: PreferenceReading,
    ) -> Result<(), ConversationError> {
        let Some(observed) = facts.observed.as_ref() else {
            return Ok(());
        };
        let Some(prompt) = facts.prompt.clone() else {
            return Ok(());
        };
        let at_ms = self.inner.clock.unix_milliseconds();
        let execution_id = ExecutionId::new(uuid::Uuid::new_v4().to_string())
            .map_err(|_| ConversationError::InvalidInput)?;
        store
            .accept(
                ScheduleDraft {
                    conversation: facts.conversation.clone(),
                    causal_execution: observed.causal_execution.clone(),
                    execution_id: execution_id.as_str().to_owned(),
                    due_at_ms,
                    cause,
                    actor,
                    agent: facts.agent.clone(),
                    model: facts.model.clone(),
                    prompt,
                    organization_id: facts.organization_id.clone(),
                    principal_id: facts.principal_id.clone(),
                    surface_id: facts.surface_id.clone(),
                    action_id: facts.action_id.clone(),
                    initiation: facts.initiation.clone(),
                    grant_id: facts.grant_id.clone(),
                    policy_revision: facts.policy_revision,
                    tools_checked: facts.tools_checked,
                    preference_revision: standing.revision,
                    history: facts.history.clone(),
                },
                at_ms,
            )
            .await?;
        Ok(())
    }

    async fn usage_limit_facts(
        &self,
        id: &ConversationId,
    ) -> Result<Option<UsageLimitFacts>, ConversationError> {
        let Some(record) =
            super::super::load_conversation(self.inner.metadata.as_ref(), id).await?
        else {
            return Ok(None);
        };
        let initiator = super::super::OwnerAuditInitiator::of(&record);
        let Ok(person) = initiator.audit_principal() else {
            return Ok(None);
        };
        let default_initiation = initiator.initiation_label();
        let Some(agent) = record.agent() else {
            return Ok(Some(UsageLimitFacts {
                conversation: id.to_string(),
                agent: String::new(),
                model: record.model().as_str().to_owned(),
                observed: None,
                prompt: None,
                organization_id: record.organization().as_str().to_owned(),
                principal_id: person.as_str().to_owned(),
                surface_id: String::new(),
                action_id: String::new(),
                initiation: default_initiation.into(),
                grant_id: None,
                policy_revision: None,
                tools_checked: false,
                history: HistoryGeneration {
                    incarnation: String::new(),
                    position: 0,
                    generation: 0,
                },
            }));
        };
        let Some(committed) = self.committed_history(id).await? else {
            return Ok(None);
        };
        let Some(snapshot) = committed.snapshot() else {
            return Ok(None);
        };
        let classified = snapshot
            .invocations
            .iter()
            .map(invocation_limit)
            .collect::<Vec<_>>();
        let observed_invocation = crate::domain::observed_limit_index(&classified)
            .map(|index| &snapshot.invocations[index]);
        let observed = observed_invocation.map(|invocation| {
            let limit = invocation
                .result
                .as_ref()
                .and_then(|result| result.as_ref().err())
                .and_then(nessa_agent_ports::agent_execution::agents::AgentError::usage_limit);
            crate::domain::ObservedUsageLimit {
                causal_execution: invocation.request.execution_id.as_str().to_owned(),
                resets_at_ms: limit.and_then(|limit| {
                    (limit.recovery()
                        == nessa_agent_ports::agent_execution::agents::UsageLimitRecovery::TimedReset)
                        .then_some(limit.resets_at_ms())
                        .flatten()
                }),
                agent: agent.name().to_owned(),
                model: record.model().as_str().to_owned(),
            }
        });
        let (
            surface_id,
            action_id,
            initiation,
            grant_id,
            policy_revision,
            tools_checked,
            principal,
            prompt,
        ) = if let Some(invocation) = observed_invocation {
            let agent_authored = matches!(
                invocation.initiation.initiator(),
                Initiator::Agent(_) | Initiator::Shared(_)
            );
            let (initiation, grant_id, policy_revision, tools_checked) =
                initiation_fields(&invocation.initiation);
            (
                invocation.actor.surface_id().to_owned(),
                invocation.actor.request_id().to_owned(),
                initiation,
                grant_id,
                policy_revision,
                tools_checked,
                invocation.actor.principal_id().to_owned(),
                (!agent_authored).then(|| {
                    continuation_prompt(
                        invocation.request.user_message.text_str(),
                        self.inner.limits.max_input_bytes,
                    )
                }),
            )
        } else {
            (
                String::new(),
                String::new(),
                default_initiation.into(),
                None,
                None,
                false,
                person.as_str().to_owned(),
                None,
            )
        };
        Ok(Some(UsageLimitFacts {
            conversation: id.to_string(),
            agent: agent.name().to_owned(),
            model: record.model().as_str().to_owned(),
            observed,
            prompt,
            organization_id: record.organization().as_str().to_owned(),
            principal_id: principal,
            surface_id,
            action_id,
            initiation,
            grant_id,
            policy_revision,
            tools_checked,
            history: HistoryGeneration {
                incarnation: committed.incarnation().to_owned(),
                position: committed.position(),
                generation: 0,
            },
        }))
    }

    async fn schedule_every_owner(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        enabled_by_person: bool,
        actor: ScheduleActor,
        visited: &mut Vec<ConversationId>,
    ) -> Result<(), ConversationError> {
        let owners = self.inner.listing.owners().await?;
        for owner in owners {
            let mut cursor = None::<crate::application::ObservationCursor>;
            loop {
                let page = self
                    .inner
                    .listing
                    .observe(
                        &owner,
                        false,
                        cursor.clone(),
                        nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES,
                        &Reader::Owner,
                    )
                    .await?;
                let complete = page.complete;
                let next = page.cursor;
                let mut page_ids = Vec::new();
                for row in page.conversations {
                    let id = row.conversation.id().clone();
                    let beside = self.inner.metadata.side_chats(&id).await?;
                    let begun = beside.into_iter().filter(|side| side.begun);
                    for id in std::iter::once(id).chain(begun.map(|side| side.id)) {
                        self.apply_usage_limit_plan(&id, store, enabled_by_person, actor.clone())
                            .await?;
                        page_ids.push(id);
                    }
                }
                if fold_catalogue_page(&mut cursor, complete, next, page_ids, visited)? {
                    break;
                }
            }
        }
        Ok(())
    }

    pub async fn deliver_due_scheduled(&self) -> Option<u64> {
        let store = self.scheduled_messages()?;
        self.retire_finished_submit_retries(&store).await;
        let now = self.inner.clock.unix_milliseconds();
        if store.preference().await.is_err() {
            return Some(SCHEDULE_RETRY_MS);
        }
        let rows = match store.claim_due(now, 8).await {
            Ok(rows) => rows,
            Err(_) => return Some(SCHEDULE_RETRY_MS),
        };
        let mut claimed = 0_usize;
        let mut held = 0_usize;
        for row in rows {
            claimed += 1;
            match self.deliver_scheduled(store.clone(), row).await {
                DeliveredStep::Held => held += 1,
                DeliveredStep::Quiet => {}
            }
        }
        let now = self.inner.clock.unix_milliseconds();
        let next = match store.next_due(now).await {
            Ok(next) => next,
            Err(_) => return Some(SCHEDULE_RETRY_MS),
        };
        let mut due = next.map(|at| at.saturating_sub(now).max(1));
        if held > 0 && held == claimed && matches!(due, Some(wait) if wait <= 1) {
            due = None;
        }
        let hold = self.soonest_reconcile_hold(&store, now).await;
        match (due, hold) {
            (Some(due), Some(hold)) => Some(due.min(hold)),
            (Some(due), None) => Some(due),
            (None, Some(hold)) => Some(hold),
            (None, None) => None,
        }
    }

    pub async fn run_scheduled_messages(&self) {
        let mut caught_up = self.scheduled_messages().is_none();
        let mut catch_up_failures = 0_u32;
        loop {
            if self.inner.retirement.get().is_some() {
                return;
            }
            let wakeup = self.inner.sending.schedule_wakeup.notified();
            let mut catch_up_wait = None;
            if !caught_up {
                if let Some(store) = self.scheduled_messages() {
                    match store.preference().await {
                        Ok(reading) => {
                            if reading.enabled {
                                let mut visited = Vec::new();
                                match self
                                    .schedule_every_owner(
                                        &store,
                                        false,
                                        ScheduleActor::system(),
                                        &mut visited,
                                    )
                                    .await
                                {
                                    Ok(()) => {
                                        caught_up = true;
                                        catch_up_failures = 0;
                                    }
                                    Err(error) => {
                                        catch_up_failures = catch_up_failures.saturating_add(1);
                                        let retry = attempt_backoff(catch_up_failures);
                                        catch_up_wait = Some(retry);
                                        tracing::warn!(
                                            %error,
                                            retry_ms = retry,
                                            "a usage-limit continuation scan did not finish"
                                        );
                                    }
                                }
                                for id in &visited {
                                    self.inner.live_changes.publish(id);
                                }
                            } else {
                                caught_up = true;
                                catch_up_failures = 0;
                            }
                        }
                        Err(error) => {
                            catch_up_failures = catch_up_failures.saturating_add(1);
                            let retry = attempt_backoff(catch_up_failures);
                            catch_up_wait = Some(retry);
                            tracing::warn!(
                                %error,
                                retry_ms = retry,
                                "the usage-limit preference could not be read; the catch-up scan waits"
                            );
                        }
                    }
                }
            }
            let reconcile_wait = self.retry_due_reconciles().await;
            let wait = next_pass_wait(
                self.deliver_due_scheduled().await,
                catch_up_wait,
                reconcile_wait,
            );
            tokio::select! {
                () = async {
                    match wait {
                        Some(wait) => {
                            clock::sleep(Duration::from_millis(wait.min(SCHEDULE_LOOK_AGAIN_MS)))
                                .await
                        }
                        None => std::future::pending().await,
                    }
                } => {}
                () = wakeup => {}
                () = self.retired() => return,
            }
        }
    }

    async fn deliver_scheduled(
        &self,
        store: Arc<dyn ScheduledMessageStore>,
        row: ScheduledMessage,
    ) -> DeliveredStep {
        let Ok(id) = ConversationId::new(&row.conversation) else {
            return DeliveredStep::Quiet;
        };
        if self
            .reconcile_wait_remaining(&store, &row.conversation)
            .await
            .is_some()
            || self.submit_wait_remaining(&row.execution_id).is_some()
        {
            return DeliveredStep::Held;
        }
        let threads = self.thread_admission(&id).await;
        let admission = self.inner.admission.clone().read_owned().await;
        if self.inner.retirement.get().is_some() {
            return DeliveredStep::Held;
        }
        let selection = Arc::new(SubmissionPermit {
            profile: Default::default(),
            _outer: Some((threads, admission)),
            _selection: self.inner.records.mode_changes().lock(&id).await,
        });
        let enabled = match store.preference().await {
            Ok(reading) => reading.enabled,
            Err(_) => {
                self.note_uncommitted_submit(&row);
                return DeliveredStep::Held;
            }
        };
        let submitting = match store.status(&row.execution_id).await {
            Ok(Some(status)) => status == "submitting",
            Ok(None) => false,
            Err(_) => {
                self.note_uncommitted_submit(&row);
                return DeliveredStep::Held;
            }
        };
        if !submitting
            && self
                .recover_scheduled_selection(SelectionHeld::of_permit(&selection), &id, &row)
                .await
                .is_err()
        {
            self.note_uncommitted_submit(&row);
            return DeliveredStep::Held;
        }
        if enabled
            && !submitting
            && !row.prompt.is_empty()
            && self
                .apply_usage_limit_plan(&id, &store, false, ScheduleActor::system())
                .await
                .is_err()
        {
            let wait = self.note_reconcile_failure(&store, &row.conversation).await;
            tracing::warn!(
                conversation = %row.conversation,
                retry_ms = wait,
                "a usage-limit delivery could not reconcile; the row stays delivering"
            );
            return DeliveredStep::Held;
        }
        let now = self.inner.clock.unix_milliseconds();
        match store.begin_submit(&row.execution_id, now).await {
            Ok(true) => {}
            Ok(false) => return DeliveredStep::Quiet,
            Err(error) => {
                let wait = self.note_uncommitted_submit(&row);
                tracing::warn!(
                    execution_id = %row.execution_id,
                    %error,
                    retry_ms = wait,
                    "a scheduled submit could not be claimed; the row stays delivering"
                );
                return DeliveredStep::Held;
            }
        }
        let lease_until = now.saturating_add(FENCE_LEASE_MS);
        let held = self
            .finish_fenced_submit(store.clone(), id, &row, lease_until, selection)
            .await;
        let _ = store.release_submit(&row.execution_id).await;
        if held {
            DeliveredStep::Held
        } else {
            DeliveredStep::Quiet
        }
    }

    async fn finish_fenced_submit(
        &self,
        store: Arc<dyn ScheduledMessageStore>,
        id: ConversationId,
        row: &ScheduledMessage,
        lease_until: u64,
        selection: Arc<SubmissionPermit>,
    ) -> bool {
        let lost = Arc::new(AtomicBool::new(false));
        let renew = {
            let store = store.clone();
            let execution_id = row.execution_id.clone();
            let clock = self.inner.clock.clone();
            let lost = lost.clone();
            let task = tokio::spawn(async move {
                renew_while_held(store, execution_id, clock, lost, lease_until).await;
            });
            task
        };
        let _renew = StopRenew(renew);
        if self.inner.clock.unix_milliseconds() >= lease_until {
            lost.store(true, Ordering::SeqCst);
            return false;
        }
        let Some(commands) = self.commands() else {
            if lost.load(Ordering::SeqCst) {
                return false;
            }
            return !self.hold_submit_retry(&store, row).await;
        };
        let receipt = self
            .recover_submission_receipt(commands.clone(), &id, row)
            .await;
        if lost.load(Ordering::SeqCst) {
            return false;
        }
        match receipt {
            Ok(Some((outcome, cause))) => {
                return self
                    .persist_observed_outcome(&store, row, outcome, cause)
                    .await
            }
            Ok(None) => {}
            Err(ConversationError::Storage(_)) => {
                self.note_uncommitted_submit(row);
                return true;
            }
            Err(_) => return !self.hold_submit_retry(&store, row).await,
        }
        if row.prompt.is_empty() {
            return self
                .persist_observed_outcome(
                    &store,
                    row,
                    ScheduleSettlement::Unconfirmed,
                    ContinuationCause::ConversationDeleted.as_str(),
                )
                .await;
        }
        match self
            .recover_scheduled_selection(SelectionHeld::of_permit(&selection), &id, row)
            .await
        {
            Err(_) => return !self.hold_submit_retry(&store, row).await,
            Ok(false) => {}
            Ok(true) => {
                let receipt = self
                    .recover_submission_receipt(commands.clone(), &id, row)
                    .await;
                if lost.load(Ordering::SeqCst) {
                    return false;
                }
                match receipt {
                    Ok(Some((outcome, cause))) => {
                        return self
                            .persist_observed_outcome(&store, row, outcome, cause)
                            .await
                    }
                    Ok(None) => {}
                    Err(_) => return !self.hold_submit_retry(&store, row).await,
                }
            }
        }
        let invalidated = store.invalidated_selection(&row.execution_id).await;
        if lost.load(Ordering::SeqCst) {
            return false;
        }
        match invalidated {
            Ok(Some(change)) => {
                return self
                    .retire_scheduled_submission(
                        &store,
                        commands,
                        id,
                        row,
                        &lost,
                        change.refusal_plan(),
                    )
                    .await
            }
            Ok(None) => {}
            Err(_) => return !self.hold_submit_retry(&store, row).await,
        }
        match store.preference().await {
            Ok(reading) if !reading.enabled => {
                return self
                    .retire_scheduled_submission(
                        &store,
                        commands,
                        id,
                        row,
                        &lost,
                        MutationPlan::NoEffect,
                    )
                    .await;
            }
            Ok(_) => {}
            Err(_) => return !self.hold_submit_retry(&store, row).await,
        }
        let change = match super::super::load_conversation(self.inner.metadata.as_ref(), &id).await
        {
            Ok(Some(record))
                if record
                    .agent()
                    .is_some_and(|agent| agent.name() != row.agent) =>
            {
                Some(MutationPlan::AgentChanged)
            }
            Ok(Some(record)) if record.model().as_str() != row.model => {
                Some(MutationPlan::ModelChanged)
            }
            Ok(_) => None,
            Err(_) => return !self.hold_submit_retry(&store, row).await,
        };
        if let Some(change) = change {
            return self
                .retire_scheduled_submission(&store, commands, id, row, &lost, change)
                .await;
        }
        let (caller, initiation) = match (schedule_caller(row), continuation_initiation(row)) {
            (Ok(caller), Ok(initiation)) => (caller, initiation),
            _ => {
                if lost.load(Ordering::SeqCst) {
                    return false;
                }
                return self
                    .persist_observed_outcome(&store, row, ScheduleSettlement::Refused, "revoked")
                    .await;
            }
        };
        if lost.load(Ordering::SeqCst) {
            return false;
        }
        match self
            .submit_command_permitted(
                commands,
                id,
                caller.clone(),
                caller,
                initiation,
                false,
                row.execution_id.clone(),
                super::super::SubmittedMessage {
                    uploads: Vec::new(),
                    text: row.prompt.clone(),
                    ..Default::default()
                },
                super::super::SubmissionMode::Queue,
                false,
                Some(selection),
                None,
            )
            .await
        {
            Ok(_) => {
                if lost.load(Ordering::SeqCst) {
                    return false;
                }
                self.persist_observed_outcome(
                    &store,
                    row,
                    ScheduleSettlement::Delivered,
                    "delivered",
                )
                .await
            }
            Err(error) => {
                if lost.load(Ordering::SeqCst) {
                    return false;
                }
                if let Some((outcome, cause)) = settled_outcome(&error) {
                    self.persist_observed_outcome(&store, row, outcome, cause)
                        .await
                } else {
                    !self.hold_submit_retry(&store, row).await
                }
            }
        }
    }

    async fn recover_scheduled_selection(
        &self,
        held: SelectionHeld<'_>,
        id: &ConversationId,
        row: &ScheduledMessage,
    ) -> Result<bool, ConversationError> {
        let caller = schedule_caller(row)?;
        let mut recovered = false;
        if self
            .inner
            .metadata
            .pending_model_change(id)
            .await?
            .is_some()
        {
            recovered = true;
            self.recover_model_change(held, id, &caller).await?;
            self.refuse_pending_model_change(id, &caller).await?;
        }
        if let Some(pending) = self.inner.metadata.pending_agent_switch(id).await? {
            recovered = true;
            self.carry_switch(held, &caller, &pending).await?;
            self.finish_agent_switch_before_submission(id).await?;
        }
        Ok(recovered)
    }

    async fn recover_submission_receipt(
        &self,
        commands: Arc<dyn CreationStorage>,
        id: &ConversationId,
        row: &ScheduledMessage,
    ) -> Result<Option<(ScheduleSettlement, &'static str)>, ConversationError> {
        let binding = scheduled_submit_binding(id, row)?;
        let receipt = MutationCoordinator::new(commands)
            .lookup(
                &binding,
                &CancelUnattemptedSubmission(MutationPlan::NoEffect),
            )
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        if let Some(receipt) = &receipt {
            if receipt.stage() == MutationStage::Settled {
                return submission_receipt_outcome(receipt)
                    .map(Some)
                    .ok_or(ConversationError::Unavailable);
            }
        }
        if self.execution_saved(id, &row.execution_id).await? {
            return Ok(Some((ScheduleSettlement::Delivered, "delivered")));
        }
        match receipt {
            None => Ok(None),
            Some(receipt) if receipt.stage() == MutationStage::Accepted => Ok(None),
            Some(receipt) => submission_receipt_outcome(&receipt)
                .map(Some)
                .ok_or(ConversationError::Unavailable),
        }
    }

    async fn retire_scheduled_submission(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        commands: Arc<dyn CreationStorage>,
        id: ConversationId,
        row: &ScheduledMessage,
        lost: &AtomicBool,
        plan: MutationPlan,
    ) -> bool {
        let recovered = async {
            let binding = scheduled_submit_binding(&id, row)?;
            let receipt = match MutationCoordinator::new(commands)
                .execute(binding, Arc::new(CancelUnattemptedSubmission(plan)))
                .await
            {
                Ok(receipt) => receipt,
                Err(MutationFailure::Interrupted(receipt)) => *receipt,
                Err(_) => return Err(ConversationError::Unavailable),
            };
            if receipt.stage() == MutationStage::Settled {
                return Ok(submission_receipt_outcome(&receipt));
            }
            if self.execution_saved(&id, &row.execution_id).await? {
                return Ok(Some((ScheduleSettlement::Delivered, "delivered")));
            }
            Ok::<_, ConversationError>(submission_receipt_outcome(&receipt))
        }
        .await;
        if lost.load(Ordering::SeqCst) {
            return false;
        }
        match recovered {
            Ok(Some((outcome, cause))) => {
                self.persist_observed_outcome(store, row, outcome, cause)
                    .await
            }
            Ok(None) | Err(_) => !self.hold_submit_retry(store, row).await,
        }
    }

    async fn persist_observed_outcome(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        row: &ScheduledMessage,
        outcome: ScheduleSettlement,
        cause: &str,
    ) -> bool {
        let now = self.inner.clock.unix_milliseconds();
        match store
            .record_outcome(&row.execution_id, outcome, cause, now)
            .await
        {
            Ok(()) => {
                self.forget_submit_retry(&row.execution_id);
                if let Ok(id) = ConversationId::new(&row.conversation) {
                    self.inner.live_changes.publish(&id);
                }
                false
            }
            Err(ConversationError::NotFound) => {
                self.forget_submit_retry(&row.execution_id);
                false
            }
            Err(error) => {
                tracing::warn!(
                    execution_id = %row.execution_id,
                    %error,
                    "a scheduled outcome could not be recorded; the row waits for another attempt"
                );
                !self.hold_submit_retry(store, row).await
            }
        }
    }

    async fn hold_submit_retry(
        &self,
        store: &Arc<dyn ScheduledMessageStore>,
        row: &ScheduledMessage,
    ) -> bool {
        let now = self.inner.clock.unix_milliseconds();
        let previous = row
            .retry_failures
            .max(self.submit_retry_failures(&row.execution_id));
        let (failures, retry_at) = next_attempt(now, previous);
        match store
            .defer_submit(&row.execution_id, failures, retry_at, now)
            .await
        {
            Ok(true) => {
                self.forget_submit_retry(&row.execution_id);
                true
            }
            Ok(false) => {
                self.remember_submit_retry(&row.execution_id, failures, retry_at);
                tracing::warn!(
                    execution_id = %row.execution_id,
                    retry_ms = retry_at.saturating_sub(now),
                    "a retryable scheduled submission could not be deferred"
                );
                false
            }
            Err(error) => {
                self.remember_submit_retry(&row.execution_id, failures, retry_at);
                tracing::warn!(
                    execution_id = %row.execution_id,
                    %error,
                    retry_ms = retry_at.saturating_sub(now),
                    "a retryable scheduled submission could not be deferred"
                );
                false
            }
        }
    }

    pub async fn execution_saved(
        &self,
        id: &ConversationId,
        execution_id: &str,
    ) -> Result<bool, ConversationError> {
        let execution =
            ExecutionId::new(execution_id).map_err(|_| ConversationError::InvalidInput)?;
        self.has_submission(id, &execution).await
    }
}

struct CancelUnattemptedSubmission(MutationPlan);

impl MutationTarget for CancelUnattemptedSubmission {
    type Error = ConversationError;

    fn check(
        &self,
        _: &MutationBinding,
        _: Option<MutationStage>,
    ) -> CreationFuture<'_, (), Self::Error> {
        Box::pin(async { Ok(()) })
    }

    fn classify(&self, _: &MutationBinding) -> CreationFuture<'_, MutationPlan, Self::Error> {
        Box::pin(async { Ok(self.0) })
    }

    fn effect(
        &self,
        _: &MutationBinding,
    ) -> CreationFuture<'_, MutationOutcome, CreationInitializationFailure<Self::Error>> {
        Box::pin(async {
            Err(CreationInitializationFailure::Target(
                ConversationError::Unavailable,
            ))
        })
    }
}

fn submission_receipt_outcome(
    receipt: &MutationReceipt,
) -> Option<(ScheduleSettlement, &'static str)> {
    match (receipt.stage(), receipt.outcome()) {
        (MutationStage::Attempted, _) => Some((
            ScheduleSettlement::Unconfirmed,
            ContinuationCause::SubmissionInterrupted.as_str(),
        )),
        (MutationStage::Settled, Some(MutationOutcome::Dispatched)) => {
            Some((ScheduleSettlement::Delivered, "delivered"))
        }
        (MutationStage::Settled, Some(MutationOutcome::ModelChangedBeforeAttempt)) => Some((
            ScheduleSettlement::Refused,
            ContinuationCause::ModelChanged.as_str(),
        )),
        (MutationStage::Settled, Some(MutationOutcome::AgentChangedBeforeAttempt)) => Some((
            ScheduleSettlement::Refused,
            ContinuationCause::AgentChanged.as_str(),
        )),
        (MutationStage::Settled, Some(MutationOutcome::RefusedBeforeAttempt)) => Some((
            ScheduleSettlement::Refused,
            ContinuationCause::PreferenceDisabled.as_str(),
        )),
        (
            MutationStage::Settled,
            Some(MutationOutcome::NoEffect | MutationOutcome::RefusedAfterSave),
        ) => Some((ScheduleSettlement::Refused, "revoked")),
        (MutationStage::Settled, Some(MutationOutcome::UnavailableAfterSave)) => {
            Some((ScheduleSettlement::Refused, "unavailable"))
        }
        _ => None,
    }
}

enum DeliveredStep {
    Held,
    Quiet,
}

fn next_attempt(now_ms: u64, previous: u32) -> (u32, u64) {
    let failures = previous.saturating_add(1);
    let retry_at = now_ms.saturating_add(attempt_backoff(failures));
    (failures, retry_at)
}

fn attempt_backoff(failures: u32) -> u64 {
    let mut wait = SCHEDULE_RETRY_MS;
    for _ in 0..failures.saturating_sub(1) {
        let doubled = wait.saturating_mul(2);
        if doubled >= CATCH_UP_RETRY_MAX_MS {
            return CATCH_UP_RETRY_MAX_MS;
        }
        wait = doubled;
    }
    wait
}

fn sooner_hold(soonest: Option<u64>, retry_at: u64, now: u64) -> Option<u64> {
    if retry_at <= now {
        return soonest;
    }
    let wait = retry_at - now;
    Some(soonest.map_or(wait, |current| current.min(wait)))
}

fn next_pass_wait(
    delivery: Option<u64>,
    catch_up: Option<u64>,
    reconcile: Option<u64>,
) -> Option<u64> {
    [delivery, catch_up, reconcile].into_iter().flatten().min()
}

async fn renew_while_held(
    store: Arc<dyn ScheduledMessageStore>,
    execution_id: String,
    clock: Arc<dyn Clock>,
    lost: Arc<AtomicBool>,
    mut deadline: u64,
) {
    loop {
        if clock.unix_milliseconds() >= deadline {
            lost.store(true, Ordering::SeqCst);
            return;
        }
        let until_renew = deadline
            .saturating_sub(clock.unix_milliseconds())
            .min(FENCE_RENEW_EVERY_MS);
        clock::sleep(Duration::from_millis(until_renew)).await;
        if clock.unix_milliseconds() >= deadline {
            lost.store(true, Ordering::SeqCst);
            return;
        }
        loop {
            let now = clock.unix_milliseconds();
            if now >= deadline {
                lost.store(true, Ordering::SeqCst);
                return;
            }
            match store.renew_fence(&execution_id, now).await {
                Ok(true) => {
                    deadline = now.saturating_add(FENCE_LEASE_MS);
                    break;
                }
                Ok(false) => {
                    lost.store(true, Ordering::SeqCst);
                    return;
                }
                Err(error) => {
                    tracing::debug!(
                        %error,
                        %execution_id,
                        "the submitting lease could not be renewed; retrying"
                    );
                    if clock.unix_milliseconds() >= deadline {
                        lost.store(true, Ordering::SeqCst);
                        return;
                    }
                    clock::sleep(Duration::from_millis(FENCE_RENEW_RETRY_MS)).await;
                }
            }
        }
    }
}

struct StopRenew(tokio::task::JoinHandle<()>);

impl Drop for StopRenew {
    fn drop(&mut self) {
        self.0.abort();
    }
}

struct UsageLimitFacts {
    conversation: String,
    agent: String,
    model: String,
    observed: Option<crate::domain::ObservedUsageLimit>,
    prompt: Option<String>,
    organization_id: String,
    principal_id: String,
    surface_id: String,
    action_id: String,
    initiation: String,
    grant_id: Option<String>,
    policy_revision: Option<u64>,
    tools_checked: bool,
    history: HistoryGeneration,
}

fn fold_catalogue_page<T, C: Clone + PartialEq>(
    cursor: &mut Option<C>,
    complete: bool,
    next: Option<C>,
    items: impl IntoIterator<Item = T>,
    out: &mut Vec<T>,
) -> Result<bool, ConversationError> {
    out.extend(items);
    if complete {
        return Ok(true);
    }
    let next = next.ok_or(ConversationError::Unavailable)?;
    if cursor.as_ref() == Some(&next) {
        return Err(ConversationError::Unavailable);
    }
    *cursor = Some(next);
    Ok(false)
}

fn facts_causal(facts: &UsageLimitFacts) -> String {
    facts
        .observed
        .as_ref()
        .map(|observed| observed.causal_execution.clone())
        .unwrap_or_default()
}

pub fn continuation_prompt(user_text: &str, max_bytes: usize) -> String {
    const NOTICE: &str =
        "The usage limit reset. Continue the request that was waiting.\n\nThe request was:\n";
    if max_bytes == 0 {
        return String::new();
    }
    let notice_end = floor_bytes(NOTICE, max_bytes);
    let mut prompt = NOTICE[..notice_end].to_owned();
    let room = max_bytes.saturating_sub(prompt.len());
    if room == 0 {
        return prompt;
    }
    let text = user_text.trim();
    let end = floor_bytes(text, room);
    prompt.push_str(&text[..end]);
    prompt
}

fn floor_bytes(text: &str, max: usize) -> usize {
    if text.len() <= max {
        return text.len();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

fn invocation_limit(
    invocation: &nessa_agent_ports::agent_execution::sessions::InvocationRecord,
) -> crate::domain::InvocationLimit {
    use crate::domain::InvocationLimit;
    match invocation.result.as_ref() {
        None => InvocationLimit::Unsettled,
        Some(result) => match result
            .as_ref()
            .err()
            .and_then(nessa_agent_ports::agent_execution::agents::AgentError::usage_limit)
        {
            Some(_) => InvocationLimit::UsageLimit,
            None => InvocationLimit::Settled,
        },
    }
}

pub fn continuation_initiation(row: &ScheduledMessage) -> Result<Initiation, ConversationError> {
    if matches!(row.initiation.as_str(), "owner" | "group" | "system") {
        return Ok(Initiation::owner());
    }
    if row.initiation != "grant" {
        return Err(ConversationError::InvalidInput);
    }
    let grant = GrantInitiator::new(
        row.grant_id.clone().unwrap_or_default(),
        row.policy_revision.unwrap_or(0),
    )
    .map_err(|_| ConversationError::InvalidInput)?;
    Ok(if row.tools_checked {
        Initiation::checked_grant(grant)
    } else {
        Initiation::grant(grant)
    })
}

fn scheduled_submit_binding(
    id: &ConversationId,
    row: &ScheduledMessage,
) -> Result<MutationBinding, ConversationError> {
    if let Some(evidence) = &row.command_evidence {
        return evidence.binding(id, &row.execution_id);
    }
    ConversationService::submit_lookup(
        id,
        &schedule_caller(row)?,
        &row.execution_id,
        &super::super::SubmittedMessage {
            uploads: Vec::new(),
            text: row.prompt.clone(),
            ..Default::default()
        },
        super::super::SubmissionMode::Queue,
    )
}

fn schedule_caller(row: &ScheduledMessage) -> Result<ConversationCaller, ConversationError> {
    Ok(ConversationCaller {
        organization_id: nessa_auth_ports::domain::OrganizationId::new(&row.organization_id)
            .map_err(|_| ConversationError::InvalidInput)?,
        principal_id: nessa_auth_ports::domain::PrincipalId::new(&row.principal_id)
            .map_err(|_| ConversationError::InvalidInput)?,
        surface_id: row.surface_id.clone(),
        action_id: row.execution_id.clone(),
        person: None,
    })
}

fn settled_outcome(
    error: &nessa_agent_ports::agent_execution::commands::MutationFailure<ConversationError>,
) -> Option<(ScheduleSettlement, &'static str)> {
    use nessa_agent_ports::agent_execution::commands::MutationFailure;
    if matches!(error, MutationFailure::Interrupted(_)) {
        return Some((
            ScheduleSettlement::Unconfirmed,
            ContinuationCause::SubmissionInterrupted.as_str(),
        ));
    }
    let MutationFailure::Target(error) = error else {
        return None;
    };
    match error.cause() {
        ConversationError::Deleted => Some((ScheduleSettlement::Refused, "deleted")),
        ConversationError::NotFound => Some((ScheduleSettlement::Refused, "not_found")),
        ConversationError::Revoked | ConversationError::RevokedAfterSave => {
            Some((ScheduleSettlement::Refused, "revoked"))
        }
        ConversationError::UnavailableAfterSave => {
            Some((ScheduleSettlement::Refused, "unavailable"))
        }
        ConversationError::ModelNotOfferedByProvider => {
            Some((ScheduleSettlement::Refused, "model_not_offered_by_provider"))
        }
        _ => None,
    }
}

pub fn initiation_fields(initiation: &Initiation) -> (String, Option<String>, Option<u64>, bool) {
    match initiation.initiator() {
        Initiator::Owner => ("owner".into(), None, None, false),
        Initiator::Grant(grant) => (
            "grant".into(),
            Some(grant.grant().to_owned()),
            Some(grant.policy_revision()),
            initiation.tools() == ToolChecking::Checked,
        ),
        Initiator::Shared(person) => (
            "shared".into(),
            Some(person.person().to_owned()),
            None,
            true,
        ),
        Initiator::Agent(_) => ("agent".into(), None, None, false),
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/scheduled_messages.rs"]
mod tests;

#[cfg(test)]
mod retry_bound_tests {
    use super::*;

    #[test]
    fn continuation_initiation_accepts_group_and_system_labels() {
        for label in ["owner", "group", "system"] {
            let row = ScheduledMessage {
                execution_id: "exec-1".into(),
                conversation: "conv-1".into(),
                organization_id: "org-1".into(),
                principal_id: "group:team".into(),
                surface_id: String::new(),
                action_id: String::new(),
                initiation: label.into(),
                grant_id: None,
                policy_revision: None,
                tools_checked: false,
                agent: "agent".into(),
                model: "default".into(),
                prompt: "continue".into(),
                causal_execution: String::new(),
                due_at_ms: 1000,
                delivering: false,
                retry_failures: 0,
                command_evidence: None,
            };
            assert!(
                continuation_initiation(&row).is_ok(),
                "expected {label} initiation to be accepted"
            );
        }
    }
}
