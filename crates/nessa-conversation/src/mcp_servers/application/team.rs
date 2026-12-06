//! The connectors a chat owned by a team reaches: its profile's, through the
//! relay, each call checked again.
//!
//! ```text
//! StandIns::servers_for ──session──▶ TeamRelay ──▶ Personal: the configured servers
//!                                               └▶ Team: the profile's connectors only
//! Relay::serve (team chat) ──admit──▶ TeamRelay ──▶ opened under the team's credential
//! stand-in, each request ──CallGate──▶ TeamRelay::admit again
//! ```
use nessa_auth::domain::OrganizationId;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::mcp::{McpError, McpOwner, McpSession};
use url::Url;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamStandIn {
    pub organization: OrganizationId,
    pub connector: ConnectorId,
    pub name: String,
    pub url: Url,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TeamSession {
    Personal,
    Team(Vec<TeamStandIn>),
}

#[async_trait::async_trait]
pub trait TeamRelay: Send + Sync {
    async fn session(&self, session: &SessionId) -> TeamSession;
    /// [`Self::session`] for a provider open of `session`, kept as what it was offered.
    async fn opened(&self, session: &SessionId) -> TeamSession {
        self.session(session).await
    }
    async fn admit(
        &self,
        session: &SessionId,
        connector: &ConnectorId,
    ) -> Result<TeamStandIn, String>;
    async fn open(
        &self,
        session: &SessionId,
        stand_in: &TeamStandIn,
        owner: McpOwner,
    ) -> Result<McpSession, McpError>;
}
