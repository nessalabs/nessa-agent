//! Maps an admitted token onto the MCP transport's authorization port.
//! The owner decides; this adapter names that decision in the SDK's error
//! type and builds the bearer one request carries.
use std::sync::Arc;

use async_trait::async_trait;
use nessa_sdk::mcp_servers::{Bearer, McpError, RemoteAuthorization};
use uuid::Uuid;

use nessa_mcp_authorization::application::{AdmissionRefusal, AdmittedToken, AuthorizationOwner};

/// The transport's view of [`AuthorizationOwner`].
pub struct TransportAuthorization {
    owner: Arc<AuthorizationOwner>,
}

impl TransportAuthorization {
    pub fn new(owner: Arc<AuthorizationOwner>) -> Self {
        Self { owner }
    }
}

#[async_trait]
impl RemoteAuthorization for TransportAuthorization {
    async fn bearer(&self, server: Uuid) -> Result<Option<Bearer>, McpError> {
        issued(self.owner.bearer(server).await)
    }

    async fn rejected(
        &self,
        server: Uuid,
        www_authenticate: &str,
    ) -> Result<Option<Bearer>, McpError> {
        self.rejected_sent(server, None, www_authenticate).await
    }

    async fn rejected_sent(
        &self,
        server: Uuid,
        sent: Option<&Bearer>,
        www_authenticate: &str,
    ) -> Result<Option<Bearer>, McpError> {
        let sent = sent.map(Bearer::generation);
        issued(self.owner.rejected(server, sent, www_authenticate).await)
    }

    async fn insufficient_scope(&self, server: Uuid, www_authenticate: &str) {
        self.owner
            .insufficient_scope(server, www_authenticate)
            .await;
    }
}

fn issued(
    result: Result<Option<AdmittedToken>, AdmissionRefusal>,
) -> Result<Option<Bearer>, McpError> {
    match result {
        Ok(None) => Ok(None),
        Ok(Some(secret)) => Ok(Some(Bearer::new(secret.access_token, secret.generation))),
        Err(AdmissionRefusal::Unauthorized) => Err(McpError::Unauthorized),
        Err(AdmissionRefusal::InsufficientScope) => Err(McpError::InsufficientScope),
        Err(AdmissionRefusal::Unreachable) => Err(McpError::Unreachable),
    }
}

#[cfg(test)]
#[path = "../../tests/composition/mcp_transport_authorization.rs"]
mod tests;
