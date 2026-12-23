use super::{ConversationCaller, ConversationError, ConversationService, Inner, LiveConversation};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    agents::{owed_turn_ids, resumed_turn_id, AgentError},
    executions::ExecutionUpdate,
    hooks::{HookError, InvocationContext, InvocationHook},
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_sdk::domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, InvocationStage, MessageKind, Resumption, SchedulingCause,
};
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use std::{
    collections::HashSet,
    ops::Deref,
    sync::{Arc, Weak},
    time::Duration,
};

pub(super) const SETTLING_LOOKS: usize = 50;
pub(super) const SETTLING_LOOK_DELAY: Duration = Duration::from_millis(100);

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
        if service.inner.thread_reports.watched(&self.conversation) {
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

/// A conversation's saved turns, and which of them recovery still has to settle.
#[derive(Default)]
pub struct SettledHistory {
    turns: Vec<InvocationRecord>,
    owed: HashSet<ExecutionId>,
}

impl SettledHistory {
    pub fn of(snapshot: &SessionSnapshot) -> Self {
        Self {
            turns: snapshot.invocations.clone(),
            owed: owed_turn_ids(snapshot).into_iter().collect(),
        }
    }
}

impl Deref for SettledHistory {
    type Target = [InvocationRecord];

    fn deref(&self) -> &Self::Target {
        &self.turns
    }
}

impl ConversationService {
    pub(super) async fn settled_history(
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

    pub(super) async fn history_with(
        &self,
        live: Option<Arc<LiveConversation>>,
        conversation: &ConversationId,
    ) -> Option<SettledHistory> {
        if let Some(live) = live {
            return live
                .agent
                .session_manager()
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

pub(super) type Ended = (&'static str, Option<String>);

pub(super) enum Found {
    Continuing,
    Finished(&'static str, Option<String>),
    Settling(Option<Ended>),
    Waiting(Option<Ended>),
}

pub(super) fn in_record(
    history: &SettledHistory,
    record: &InvocationRecord,
    failure: bool,
) -> Found {
    if let Some(next) = resumed_turn_id(history, &record.request.execution_id) {
        return invocation(history, next.as_str())
            .map(|next| in_record(history, next, failure))
            .unwrap_or(Found::Continuing);
    }
    if Resumption::of(&record.request.execution_id)
        .successor()
        .is_some()
        && history.owed.contains(&record.request.execution_id)
        && !lacks_only_its_ending(record)
    {
        return Found::Continuing;
    }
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
        Some(InvocationStage::Injected) => {
            let host = last
                .and_then(|event| event.target.as_ref())
                .and_then(|target| invocation(history, target.as_str()));
            let Some(host) = host else {
                return Found::Waiting(None);
            };
            in_record(history, host, failure)
        }
        _ => match &record.result {
            Some(result) => Found::Settling(Some((outcome(result), reply(record)))),
            None if failure && last.map(|event| event.stage) == Some(InvocationStage::Queued) => {
                Found::Settling(None)
            }
            None => Found::Waiting(None),
        },
    }
}

fn lacks_only_its_ending(record: &InvocationRecord) -> bool {
    record.result.is_some() && record.ending().is_none()
}

pub(super) fn ended_unread(history: &SettledHistory, execution: &str) -> bool {
    let mut next = invocation(history, execution);
    while let Some(record) = next {
        let Some(last) = record.scheduling.last() else {
            return false;
        };
        if last.cause == SchedulingCause::TurnStopped {
            return true;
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

pub(super) fn settled(record: &InvocationRecord) -> bool {
    record.scheduling.last().is_some_and(|event| {
        matches!(
            event.stage,
            InvocationStage::Settled | InvocationStage::Cancelled
        )
    })
}

pub(super) fn invocation<'h>(
    history: &'h [InvocationRecord],
    execution: &str,
) -> Option<&'h InvocationRecord> {
    history
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)
}

pub(super) fn outcome(result: &Result<ExecutionOutcome, impl std::fmt::Debug>) -> &'static str {
    match result {
        Ok(ExecutionOutcome::Completed) => "completed",
        Ok(ExecutionOutcome::OutputLimit) => "output_limit",
        Ok(ExecutionOutcome::RequestLimit) => "request_limit",
        Ok(ExecutionOutcome::Refused) => "refused",
        Ok(ExecutionOutcome::Cancelled) => "cancelled",
        Err(_) => "failed",
    }
}

pub(super) fn reply(record: &InvocationRecord) -> Option<String> {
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
