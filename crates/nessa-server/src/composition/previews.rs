use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_conversation::application::{ConversationCaller, ConversationService};
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_desk::previews::{AttachedWorkers, LoopbackConnections, Previews};
use nessa_session_view::domain::ConversationId;
use tokio::sync::watch;

pub(super) fn previews(product: &ProductRouteState) -> Arc<Previews> {
    Previews::new(
        Arc::new(ChatWorkers(product.conversation.service.clone())),
        Arc::new(LoopbackConnections),
        product.closing.subscribe(),
    )
}

struct ChatWorkers(Option<Arc<ConversationService>>);

#[async_trait]
impl AttachedWorkers for ChatWorkers {
    async fn of(
        &self,
        session: &AuthenticatedSession,
        conversation: &ConversationId,
    ) -> Option<watch::Receiver<u32>> {
        let asks = ConversationCaller::signed_in(session, "preview-access".into());
        let chats = self.0.as_ref()?;
        chats.preview_group(&asks, conversation).await.ok()
    }
}
