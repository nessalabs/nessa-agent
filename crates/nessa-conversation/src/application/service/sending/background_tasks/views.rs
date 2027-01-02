use super::completion_text;
use crate::application::background_tasks::BackgroundCalls;
use crate::application::service::{ConversationError, ConversationService};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_conversation_core::ConversationId;
use nessa_projection::bound_view;
use nessa_session_view::view::ConversationView;
use sha2::{Digest, Sha256};

impl ConversationService {
    pub(in crate::application::service) async fn with_background_tasks(
        &self,
        id: &ConversationId,
        mut view: ConversationView,
    ) -> Result<ConversationView, ConversationError> {
        let Some(tasks) = self.inner.sending.background_tasks.as_ref() else {
            return Ok(view);
        };
        let calls = view
            .tools
            .iter()
            .map(|tool| (tool.execution_id.clone(), tool.tool_id.clone()))
            .collect();
        let BackgroundCalls {
            records,
            unreadable,
        } = tasks
            .store
            .for_calls(id, calls)
            .await
            .map_err(|_| ConversationError::Metadata)?;
        if records.is_empty() && unreadable.is_empty() {
            return Ok(view);
        }
        let mut digest = Sha256::new();
        digest.update(view.revision.as_bytes());
        digest.update(b"background-tasks");
        for record in records {
            if let Some(tool) = view.tools.iter_mut().find(|tool| {
                tool.execution_id == record.source.execution
                    && tool.tool_id == record.source.tool_call
            }) {
                tool.background_task_id = Some(record.id.as_str().into());
                tool.title = "Background task".into();
                tool.kind = "execute".into();
                tool.started_at_ms = Some(record.lifecycle.admitted_at_ms());
                tool.ended_at_ms = record.lifecycle.ended_at_ms();
                tool.structured_content = None;
                match record.lifecycle.outcome() {
                    Some(outcome) => {
                        tool.status = if outcome.succeeded() {
                            "completed"
                        } else {
                            "failed"
                        }
                        .into();
                        tool.details = completion_text(&record, 16_384);
                    }
                    None => {
                        tool.status = "running".into();
                        tool.details = if record.lifecycle.stop().is_some() {
                            "Cancellation requested; waiting for process cleanup."
                        } else {
                            "Running in the background. Completion will continue the same session."
                        }
                        .into();
                    }
                }
                digest.update((record.id.as_str().len() as u64).to_be_bytes());
                digest.update(record.id.as_str().as_bytes());
                digest.update(record.lifecycle.revision().to_be_bytes());
            }
        }
        for (execution, call) in unreadable {
            if let Some(tool) = view
                .tools
                .iter_mut()
                .find(|tool| tool.execution_id == execution && tool.tool_id == call)
            {
                tool.title = "Background task".into();
                tool.kind = "execute".into();
                tool.structured_content = None;
                tool.status = "failed".into();
                tool.details =
                    "What Nessa saved about this background task can't be read, so how it ended is not known."
                        .into();
                digest.update(b"unreadable");
                digest.update((call.len() as u64).to_be_bytes());
                digest.update(call.as_bytes());
            }
        }
        view.revision = Sha256Digest::from_bytes(digest.finalize().into()).to_hex();
        Ok(bound_view(view))
    }
}
