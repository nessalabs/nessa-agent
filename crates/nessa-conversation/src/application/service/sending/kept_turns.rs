use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationFolder,
    ConversationService,
};
use super::named_file_nudge::{calls_in, Call};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, ExecutionOutcome, Resumption};
use nessa_agent_domain::agent_execution::tools::{ToolContentView, ToolKind};
use nessa_agent_engine::agent_execution::hooks::{DispatchStep, InvocationContext, InvocationHook};
use nessa_agent_ports::agent_execution::{agents::AgentError, hooks::HookError};
use nessa_changes::application::{SourceError, TurnChanges, TurnPlace};
use nessa_changes::domain::TurnName;
use nessa_conversation_core::ConversationId;
use std::path::PathBuf;
use std::sync::Arc;

const KEPT_TURN_SURFACE: &str = "kept-turn";

pub(in crate::application::service) struct KeptTurnHook {
    pub service: super::super::WeakService,
    pub conversation: ConversationId,
}

pub(in crate::application::service) fn turn_name(
    conversation: &ConversationId,
    execution: &ExecutionId,
) -> Option<TurnName> {
    TurnName::new(&conversation.to_string(), Resumption::of(execution).root())
}

impl InvocationHook for KeptTurnHook {
    fn reviews_permissions(&self) -> bool {
        false
    }

    fn before_dispatch(&self, context: &InvocationContext<'_>) -> Option<DispatchStep> {
        let service = self.service.upgrade()?;
        let turns = service.turn_changes()?;
        let conversation = self.conversation.clone();
        let execution = context.request.execution_id.clone();
        let name = turn_name(&conversation, &execution)?;
        Some(Box::pin(async move {
            let place = move || {
                let (service, conversation) = (service.clone(), conversation.clone());
                async move {
                    let place = service.place_of_turn(&conversation).await;
                    place.map_err(|error| {
                        SourceError::GitFailed(format!(
                            "the chat's folder could not be read: {error}"
                        ))
                    })
                }
            };
            turns
                .starts(name, execution.as_str().to_owned(), place)
                .await;
        }))
    }

    fn after_invocation(
        &self,
        context: &InvocationContext<'_>,
        _: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        let Some(service) = self.service.upgrade() else {
            return Ok(());
        };
        let execution = context.request.execution_id.clone();
        let turns = service.turn_changes();
        let name = turn_name(&self.conversation, &execution);
        if let Some((turns, name)) = turns.zip(name) {
            let conversation = self.conversation.clone();
            turns.ends(&name, async move {
                service.reported_files(&conversation, &execution).await
            });
        }
        Ok(())
    }
}

impl ConversationService {
    pub(in crate::application::service) fn turn_changes(&self) -> Option<Arc<TurnChanges>> {
        self.inner.reading.turns()
    }

    async fn place_of_turn(
        &self,
        id: &ConversationId,
    ) -> Result<Option<TurnPlace>, ConversationError> {
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await? else {
            return Ok(None);
        };
        let is_own_copy = match self.inner.environment.working_copies() {
            Some(copies) => copies.folder(&self.copy_holder(id)?)?.as_ref() == Some(&folder),
            None => false,
        };
        Ok(Some(TurnPlace {
            folder,
            is_own_copy,
        }))
    }

    async fn reported_files(&self, id: &ConversationId, execution: &ExecutionId) -> Vec<PathBuf> {
        let Ok(ConversationFolder::Folder(folder)) = self.conversation_folder(id).await else {
            return Vec::new();
        };
        let Ok(Some(record)) = load_conversation(self.inner.metadata.as_ref(), id).await else {
            return Vec::new();
        };
        let reader = ConversationCaller::owner_of(&record, KEPT_TURN_SURFACE, execution.as_str());
        let Ok(reader) = reader else {
            return Vec::new();
        };
        let Some(history) = self.settled_history(id, &reader).await else {
            return Vec::new();
        };
        let turn = Resumption::of(execution);
        let attempts = history
            .iter()
            .filter(|record| Resumption::of(&record.request.execution_id).root() == turn.root());
        let calls: Vec<Call> = attempts.flat_map(calls_in).collect();
        let written = calls.iter().flat_map(written_by);
        written.map(|path| folder.join(path)).collect()
    }

    pub(in crate::application::service) async fn forget_turns_of(&self, id: &ConversationId) {
        let Some(turns) = self.turn_changes() else {
            return;
        };
        let mut folders = Vec::new();
        if let Ok(ConversationFolder::Folder(folder)) = self.conversation_folder(id).await {
            folders.push(folder);
        }
        if let Ok(Some(channel)) = self.channel_id_of(id).await {
            folders.extend(self.channel_folder(&channel).await.ok().flatten());
        }
        for folder in folders {
            if let Err(error) = turns.forget(&folder, &id.to_string()).await {
                tracing::warn!(conversation_id = %id, ?error, "a deleted chat's kept turns could not be removed from its repository");
            }
        }
    }
}

fn written_by(call: &Call) -> Vec<String> {
    let writes = [ToolKind::Edit, ToolKind::Delete, ToolKind::Move];
    if call.seen.kind().is_some_and(|kind| writes.contains(&kind)) {
        return call.touched.clone();
    }
    let content = call.seen.content().iter().flatten();
    let diffs = content.filter_map(|content| match content.view() {
        ToolContentView::Diff { path, .. } => Some(path.as_str().to_owned()),
        _ => None,
    });
    diffs.collect()
}
