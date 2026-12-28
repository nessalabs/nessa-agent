use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::{AccessError, PortFuture};
use nessa_auth_ports::application::session::{AuthenticatedSession, SignedIn};
use nessa_product_values::Method;

#[async_trait]
pub trait AskAgain: Send + Sync {
    async fn may_call(
        &self,
        session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, AccessError>;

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
        let may = self.asks.may_call(&self.session, method).await;
        may.unwrap_or(false)
    }

    pub async fn may_reach(
        &self,
        method: &'static str,
        project: &str,
    ) -> Result<bool, AccessError> {
        self.asks.may_reach(method, project).await
    }
}

impl SignedIn for Standing {
    fn session(&self) -> &AuthenticatedSession {
        &self.session
    }

    fn may_still_call(&self, method: &'static str) -> PortFuture<'_, bool> {
        self.asks.may_call(&self.session, method)
    }
}
