use super::super::{
    ConversationCaller, ConversationError, ConversationService, Inner, LiveConversation,
};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, InvocationStage, MessageKind, Resumption, SchedulingCause,
};
use nessa_agent_domain::agent_execution::leases::LeaseId;
use nessa_agent_engine::agent_execution::hooks::{InvocationContext, InvocationHook};
use nessa_agent_ports::agent_execution::{
    agents::{finished_turn_ids, owed_turn_ids, resumed_turn_id, AgentError},
    executions::ExecutionUpdate,
    hooks::HookError,
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_conversation_core::ConversationId;
use std::{
    collections::HashSet,
    ops::Deref,
    sync::{Arc, Weak},
    time::Duration,
};

pub(in crate::application::service) const SETTLING_LOOKS: usize = 50;
pub(in crate::application::service) const SETTLING_LOOK_DELAY: Duration =
    Duration::from_millis(100);

pub struct SettledTurnHook {
    pub service: Weak<Inner>,
    pub conversation: ConversationId,
    pub lease: LeaseId,
}

impl InvocationHook for SettledTurnHook {
    fn reviews_permissions(&self) -> bool {
        false
    }

    fn after_invocation(
        &self,
        context: &InvocationContext<'_>,
        result: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        let Some(inner) = self.service.upgrade() else {
            return Ok(());
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return Ok(());
        };
        let service = ConversationService { inner };
        if service
            .inner
            .sending
            .thread_reports
            .watched(&self.conversation)
        {
            let service = service.clone();
            let child = self.conversation.clone();
            let failed = result.is_err();
            runtime.spawn(async move { service.look_for_reports(child, failed).await });
        }
        if result.is_ok() && service.named_file_nudges_bound() {
            let conversation = self.conversation.clone();
            let execution = context.request.execution_id.clone();
            let lease = self.lease.clone();
            runtime.spawn(async move {
                service
                    .look_for_named_files(conversation, execution, lease)
                    .await
            });
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct SettledHistory {
    turns: Vec<InvocationRecord>,
    owed: HashSet<ExecutionId>,
    finished: HashSet<ExecutionId>,
    posts_only: bool,
}

impl SettledHistory {
    pub fn of(snapshot: &SessionSnapshot) -> Self {
        Self {
            turns: snapshot.invocations.clone(),
            owed: owed_turn_ids(snapshot).into_iter().collect(),
            finished: finished_turn_ids(snapshot).into_iter().collect(),
            posts_only: snapshot.posts.is_some(),
        }
    }

    pub fn posts_only(&self) -> bool {
        self.posts_only
    }
}

impl Deref for SettledHistory {
    type Target = [InvocationRecord];

    fn deref(&self) -> &Self::Target {
        &self.turns
    }
}

impl ConversationService {
    pub(in crate::application::service) async fn settled_history(
        &self,
        conversation: &ConversationId,
        caller: &ConversationCaller,
    ) -> Option<SettledHistory> {
        let live = self
            .live_now(conversation, caller)
            .await
            .unwrap_or_default();
        self.history_with(live, conversation).await
    }

    pub(in crate::application::service) async fn history_with(
        &self,
        live: Option<Arc<LiveConversation>>,
        conversation: &ConversationId,
    ) -> Option<SettledHistory> {
        if let Some(live) = live {
            return live
                .agent
                .session()
                .snapshot()
                .await
                .map(|snapshot| SettledHistory::of(&snapshot));
        }
        match self.committed_with_order(conversation).await {
            Ok((committed, _)) => Some(
                committed
                    .snapshot()
                    .map(SettledHistory::of)
                    .unwrap_or_default(),
            ),
            Err(ConversationError::NotFound) => Some(SettledHistory::default()),
            Err(error) => {
                tracing::warn!(%conversation, %error, "a settled turn's history could not be read");
                None
            }
        }
    }
}

pub(in crate::application::service) type Ended = (&'static str, Option<String>);

pub(in crate::application::service) enum Found {
    Continuing,
    Finished(&'static str, Option<String>),
    Settling(Option<Ended>),
    Waiting(Option<Ended>),
}

pub(in crate::application::service) fn in_record(
    history: &SettledHistory,
    record: &InvocationRecord,
    failure: bool,
) -> Found {
    match took_it_on(history, record) {
        Some(last) => in_last(last, failure),
        None => Found::Continuing,
    }
}

pub(in crate::application::service) fn took_it_on<'h>(
    history: &'h SettledHistory,
    first: &'h InvocationRecord,
) -> Option<&'h InvocationRecord> {
    let mut record = first;
    loop {
        let host = || {
            let last = record.scheduling.last()?;
            let steered = last.stage == InvocationStage::Injected;
            invocation(history, last.target.as_ref().filter(|_| steered)?.as_str())
        };
        record = match resumed_turn_id(history, &record.request.execution_id) {
            Some(next) => invocation(history, next.as_str())?,
            None if goes_on(history, record) => return None,
            None => match host() {
                Some(host) => host,
                None => return Some(record),
            },
        };
    }
}

fn goes_on(history: &SettledHistory, record: &InvocationRecord) -> bool {
    let id = &record.request.execution_id;
    if history.finished.contains(id) {
        record.result.is_none()
    } else {
        history.owed.contains(id) && Resumption::of(id).successor().is_some()
    }
}

fn in_last(record: &InvocationRecord, failure: bool) -> Found {
    let last = record.scheduling.last();
    if settled(record) {
        return match &record.result {
            Some(result) => Found::Finished(outcome(result), reply(record)),
            None if last.is_some_and(|event| event.stage == InvocationStage::Cancelled)
                && record
                    .ending()
                    .is_some_and(|event| event.stage == InvocationStage::Settled) =>
            {
                Found::Finished("failed", None)
            }
            None => Found::Finished("cancelled", None),
        };
    }
    match last.map(|event| event.stage) {
        Some(InvocationStage::Injected) => Found::Waiting(None),
        _ => match &record.result {
            Some(result) => Found::Settling(Some((outcome(result), reply(record)))),
            None if failure && last.map(|event| event.stage) == Some(InvocationStage::Queued) => {
                Found::Settling(None)
            }
            None => Found::Waiting(None),
        },
    }
}

pub(in crate::application::service) fn ended_unread(
    history: &SettledHistory,
    execution: &str,
) -> bool {
    let mut next = invocation(history, execution);
    while let Some(record) = next {
        let Some(last) = record.scheduling.last() else {
            return false;
        };
        if last.cause == SchedulingCause::TurnStopped {
            return record.provider_report.is_none();
        }
        if record.scheduling.iter().any(|event| {
            matches!(
                event.stage,
                InvocationStage::Running | InvocationStage::Injected
            )
        }) {
            return false;
        }
        let execution = &record.request.execution_id;
        match resumed_turn_id(history, execution) {
            Some(successor) => next = invocation(history, successor.as_str()),
            None => {
                return last.stage == InvocationStage::Cancelled
                    && !history.owed.contains(execution)
            }
        }
    }
    false
}

pub(in crate::application::service) fn settled(record: &InvocationRecord) -> bool {
    record.scheduling.last().is_some_and(|event| {
        matches!(
            event.stage,
            InvocationStage::Settled | InvocationStage::Cancelled
        )
    })
}

pub(in crate::application::service) fn invocation<'h>(
    history: &'h [InvocationRecord],
    execution: &str,
) -> Option<&'h InvocationRecord> {
    history
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)
}

pub(in crate::application::service) fn outcome(
    result: &Result<ExecutionOutcome, impl std::fmt::Debug>,
) -> &'static str {
    match result {
        Ok(ExecutionOutcome::Completed) => "completed",
        Ok(ExecutionOutcome::OutputLimit) => "output_limit",
        Ok(ExecutionOutcome::RequestLimit) => "request_limit",
        Ok(ExecutionOutcome::Refused) => "refused",
        Ok(ExecutionOutcome::Cancelled) => "cancelled",
        Err(_) => "failed",
    }
}

pub(in crate::application::service) fn reply(record: &InvocationRecord) -> Option<String> {
    let mut text = String::new();
    for event in &record.events {
        match event.update() {
            ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                text.push_str(chunk.as_str());
            }
            ExecutionUpdate::Tool(_) => text.clear(),
            _ => {}
        }
    }
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::{
        executions::{Initiation, InvocationKind, SubmissionMode},
        prompts::{PromptText, UserMessage},
    };
    use nessa_agent_ports::agent_execution::{
        executions::ExecutionRequest,
        permissions::ActionContext,
        providers::{ExecutionReport, ProviderSessionState},
        sessions::{InvocationSchedulingEvent, SubmissionAcknowledgement},
    };

    fn stopped(given: bool) -> SettledHistory {
        let edge = |before, stage, cause| InvocationSchedulingEvent {
            kind: InvocationKind::Queued,
            target: None,
            before,
            stage,
            cause,
            actor: None,
            steering_failure: None,
            at_ms: None,
        };
        let cancelled = || Ok(ExecutionOutcome::Cancelled);
        let report = ExecutionReport::new(Some(cancelled()), None, ProviderSessionState::Usable);
        let running = Some(InvocationStage::Running);
        let turn = InvocationRecord {
            target_event_offset: None,
            resumed_from: None,
            decline: None,
            cancellation_delivery: None,
            submission: SubmissionMode::Queued,
            request: ExecutionRequest {
                execution_id: ExecutionId::new("turn").unwrap(),
                user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            actor: ActionContext::new("user", "phone", "send").unwrap(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: vec![],
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: vec![],
            scheduling: vec![
                edge(None, InvocationStage::Queued, SchedulingCause::Submitted),
                edge(
                    Some(InvocationStage::Queued),
                    InvocationStage::Running,
                    SchedulingCause::Dispatched,
                ),
                edge(
                    running,
                    InvocationStage::Cancelled,
                    SchedulingCause::TurnStopped,
                ),
            ],
            cancellation: None,
            provider_report: given.then_some(report),
            local_cancellation: None,
            stop_asked: None,
            local_outcome: None,
            result: Some(cancelled()),
        };
        SettledHistory {
            turns: vec![turn],
            ..SettledHistory::default()
        }
    }

    #[test]
    fn a_stopped_turn_is_unread_only_when_the_agent_never_got_it() {
        assert!(ended_unread(&stopped(false), "turn"));
        assert!(!ended_unread(&stopped(true), "turn"));
    }
}
