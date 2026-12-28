use crate::{
    application::{ConversationError, ConversationFuture, ProviderSessionEraser},
    domain::ProviderSessionErasure,
};
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_ports::agent_execution::providers::{
    ProviderSessionDeleter, ProviderSessionDeletion,
};
use std::{future::Future, pin::Pin, sync::Arc};

pub struct BindingSessionEraser {
    binding: Arc<dyn ProviderSessionDeleter>,
}
impl BindingSessionEraser {
    pub fn new(binding: Arc<dyn ProviderSessionDeleter>) -> Self {
        Self { binding }
    }
}
impl ProviderSessionEraser for BindingSessionEraser {
    fn erase(&self, session: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async move {
            let deletion = self
                .binding
                .delete_session(session)
                .await
                .map_err(|error| ConversationError::not_started(&error))?;
            Ok(match deletion {
                ProviderSessionDeletion::Deleted => ProviderSessionErasure::Deleted,
                ProviderSessionDeletion::Archived => ProviderSessionErasure::Archived,
                ProviderSessionDeletion::Acknowledged => ProviderSessionErasure::Acknowledged,
                ProviderSessionDeletion::NotListed => ProviderSessionErasure::NotListed,
                ProviderSessionDeletion::NotSupported => ProviderSessionErasure::NotSupported,
            })
        })
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        ProviderSessionDeleter::settled(&*self.binding)
    }
    fn cleanup_outstanding(&self) -> bool {
        ProviderSessionDeleter::cleanup_outstanding(&*self.binding)
    }
}
