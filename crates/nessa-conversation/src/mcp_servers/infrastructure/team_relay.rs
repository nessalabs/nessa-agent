use crate::mcp_servers::application::{TeamSession, TeamStandIn};
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::mcp::{McpError, McpOwner, McpSession};

#[async_trait::async_trait]
pub trait TeamRelay: Send + Sync {
    async fn session(&self, session: &SessionId) -> TeamSession;
    /// [`Self::session`] for a provider open of `session`, kept as what it was offered.
    async fn opened(&self, session: &SessionId) -> TeamSession {
        self.session(session).await
    }
    /// Whether `session`'s turn may send `method` to `connector` now.
    async fn admit(
        &self,
        session: &SessionId,
        connector: &ConnectorId,
        method: &str,
    ) -> Result<TeamStandIn, String>;
    async fn open(
        &self,
        session: &SessionId,
        stand_in: &TeamStandIn,
        owner: McpOwner,
    ) -> Result<McpSession, McpError>;
}
