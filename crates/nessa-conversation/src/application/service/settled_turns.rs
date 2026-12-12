use super::{ConversationCaller, ConversationError, ConversationService, Inner};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    agents::{owed_turn_ids, resumed_turn_id, AgentError},
    executions::ExecutionUpdate,
    hooks::{HookError, InvocationContext, InvocationHook},
    sessions::InvocationRecord,
};
use nessa_sdk::domain::agent_execution::executions::{
    ExecutionOutcome, InvocationStage, MessageKind, Resumption,
};
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use std::{sync::Weak, time::Duration};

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

impl ConversationService {
    pub(super) async fn settled_history(
        &self,
        conversation: &ConversationId,
        caller: &ConversationCaller,
    ) -> Option<Vec<InvocationRecord>> {
        if let Ok(Some(live)) = self.live_now(conversation, caller).await {
            return live
                .agent
                .session_manager()
                .snapshot()
                .await
                .map(|snapshot| snapshot.invocations);
        }
        match self.committed_with_order(conversation).await {
            Ok((committed, _)) => Some(
                committed
                    .snapshot()
                    .map(|snapshot| snapshot.invocations.clone())
                    .unwrap_or_default(),
            ),
            Err(ConversationError::NotFound) => Some(Vec::new()),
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
    history: &[InvocationRecord],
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
        && owed_turn_ids(history).contains(&record.request.execution_id)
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
