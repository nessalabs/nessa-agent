use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_product_values::Method;

#[async_trait]
pub trait AskAgain: Send + Sync {
    async fn may_call(&self, session: &AuthenticatedSession, method: &'static str) -> bool;
}

#[derive(Clone)]
pub struct Standing {
    session: AuthenticatedSession,
    asks: Arc<dyn AskAgain>,
}

impl Standing {
    pub fn new(session: AuthenticatedSession, asks: Arc<dyn AskAgain>) -> Self {
        Self { session, asks }
    }

    pub fn session(&self) -> &AuthenticatedSession {
        &self.session
    }

    pub async fn may_still<M: Method>(&self) -> bool {
        self.asks.may_call(&self.session, M::NAME).await
    }
}
