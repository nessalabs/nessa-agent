use super::super::sending::background_tasks::CommandStop;
use super::super::ConversationService;
use crate::application::{ConversationError, DeletionFailures};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_conversation_core::ConversationId;

impl ConversationService {
    pub(super) async fn end_running_work(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        if let Err(error) = self
            .stop_background_tasks(CommandStop::Deleted(id), actor)
            .await
        {
            return Err(incomplete(DeletionFailures {
                background_tasks: Some(error),
                ..DeletionFailures::default()
            }));
        }
        if let Some(services) = &self.inner.chat_services {
            let ended = tokio::select! {
                ended = services.chat_goes(id) => ended,
                () = self.retired() => Err(ConversationError::Unavailable),
            };
            if let Err(error) = ended {
                return Err(incomplete(DeletionFailures {
                    services: Some(error),
                    ..DeletionFailures::default()
                }));
            }
        }
        Ok(())
    }
}

fn incomplete(failures: DeletionFailures) -> ConversationError {
    ConversationError::DeletionIncomplete(Box::new(failures))
}
