use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_product_values::Method;

#[async_trait]
pub trait AskAgain: Send + Sync {
    async fn may_call(&self, session: &AuthenticatedSession, method: &'static str) -> bool;

    async fn may_reach(&self, method: &'static str, project: &str) -> Result<bool, AccessError>;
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
        self.may_still_call(M::NAME).await
    }

    pub(crate) async fn may_still_call(&self, method: &'static str) -> bool {
        self.asks.may_call(&self.session, method).await
    }

    pub async fn may_reach(
        &self,
        method: &'static str,
        project: &str,
    ) -> Result<bool, AccessError> {
        self.asks.may_reach(method, project).await
    }
}
