use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::authorization::AuthorizeAction;
use nessa_auth::application::ports::{AccessReader, Clock, Decision, PolicyEvaluator};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{Action, Resource};
use nessa_conversation::application::{ConversationCaller, ConversationService};
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_desk::previews::{AttachedWorkers, LoopbackConnections, MayPreview, Previews};
use nessa_product_values::Method;
use nessa_protocol::product::methods::PreviewOpen;
use nessa_session_view::domain::ConversationId;
use tokio::sync::watch;

pub(super) fn previews(product: &ProductRouteState) -> Arc<Previews> {
    Previews::new(
        Arc::new(TheirStanding {
            access: product.access.clone(),
            clock: product.clock.clone(),
            policy: product.policy.clone(),
            gateway: product.gateway.clone(),
        }),
        Arc::new(ChatWorkers(product.conversation.service.clone())),
        Arc::new(LoopbackConnections),
        product.closing.subscribe(),
    )
}

struct TheirStanding {
    access: Arc<dyn AccessReader>,
    clock: Arc<dyn Clock>,
    policy: Arc<dyn PolicyEvaluator>,
    gateway: Resource,
}

#[async_trait]
impl MayPreview for TheirStanding {
    async fn still(&self, session: &AuthenticatedSession) -> bool {
        let Some(action) = PreviewOpen::GRANT.and_then(|grant| Action::new(grant).ok()) else {
            return false;
        };
        let asks = AuthorizeAction {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
            policy: self.policy.as_ref(),
        };
        let decided = asks.execute(session, &action, &self.gateway).await;
        matches!(decided, Ok(Decision::Allow))
    }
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
