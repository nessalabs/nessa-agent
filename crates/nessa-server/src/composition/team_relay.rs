use crate::conversation::application::{ConversationError, ConversationService};
use crate::mcp_servers::application::{TeamSession, TeamStandIn};
use crate::mcp_servers::infrastructure::TeamRelay;
use crate::mcp_servers::infrastructure::TeamSlot;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_mcp_authorization::application::team_owner::TeamConnectorOwner;
use nessa_mcp_authorization::application::{AdmissionRefusal, AdmittedToken};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::mcp_servers::{
    Bearer, McpError, McpOwner, OpenMcpSession, RemoteAuthorization, RemoteMcpServer,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::mcp::McpServers;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

pub(super) fn fill(
    slot: &TeamSlot,
    service: ConversationService,
    servers: McpServers,
    owner: Option<Arc<TeamConnectorOwner>>,
) {
    let relay: Arc<dyn TeamRelay> = Arc::new(ServiceTeamRelay {
        service,
        servers,
        owner,
    });
    if slot.set(relay).is_err() {
        tracing::error!("the team relay was filled twice; the first stays");
    }
}

struct ServiceTeamRelay {
    service: ConversationService,
    servers: McpServers,
    owner: Option<Arc<TeamConnectorOwner>>,
}

fn conversation(session: &SessionId) -> Option<ConversationId> {
    ConversationId::new(session.as_str()).ok()
}

fn remote_id(stand_in: &TeamStandIn) -> Uuid {
    let mut hash = Sha256::new();
    for field in [
        stand_in.organization.as_str().as_bytes(),
        stand_in.connector.as_str().as_bytes(),
    ] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field);
    }
    let digest = hash.finalize();
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

#[async_trait::async_trait]
impl TeamRelay for ServiceTeamRelay {
    async fn session(&self, session: &SessionId) -> TeamSession {
        match conversation(session) {
            Some(id) => self.service.team_session(&id).await,
            None => TeamSession::Team(Vec::new()),
        }
    }

    async fn opened(&self, session: &SessionId) -> TeamSession {
        match conversation(session) {
            Some(id) => self.service.team_session_opened(&id).await,
            None => TeamSession::Team(Vec::new()),
        }
    }

    async fn admit(
        &self,
        session: &SessionId,
        connector: &ConnectorId,
        method: &str,
    ) -> Result<TeamStandIn, String> {
        let id = conversation(session).ok_or_else(|| "connector_use_denied".to_owned())?;
        self.service
            .connector_use(&id, connector, method)
            .await
            .map_err(|error| match error {
                ConversationError::Audit | ConversationError::Unavailable => {
                    "connector_use_unavailable".to_owned()
                }
                _ => "connector_use_denied".to_owned(),
            })
    }

    async fn open(
        &self,
        _session: &SessionId,
        stand_in: &TeamStandIn,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        let credentials = self.owner.clone().ok_or(McpError::Unreachable)?;
        let remote =
            RemoteMcpServer::new(remote_id(stand_in), &stand_in.name, stand_in.url.as_str())?;
        let authorization = Arc::new(TeamAuthorization {
            owner: credentials,
            stand_in: stand_in.clone(),
        });
        let session = self
            .servers
            .open_remote_authorized(remote, owner, authorization)
            .await?;
        Ok(Box::new(session))
    }
}

struct TeamAuthorization {
    owner: Arc<TeamConnectorOwner>,
    stand_in: TeamStandIn,
}

impl TeamAuthorization {
    async fn bearer_after(&self, rejected: Option<u64>) -> Result<Option<Bearer>, McpError> {
        let answer = self
            .owner
            .bearer(
                &self.stand_in.organization,
                &self.stand_in.connector,
                rejected,
            )
            .await;
        match answer {
            Ok(None) => Ok(None),
            Ok(Some(AdmittedToken {
                access_token,
                generation,
            })) => Ok(Some(Bearer::new(access_token, generation))),
            Err(AdmissionRefusal::Unauthorized) => Err(McpError::Unauthorized),
            Err(AdmissionRefusal::InsufficientScope) => Err(McpError::InsufficientScope),
            Err(AdmissionRefusal::Unreachable) => Err(McpError::Unreachable),
        }
    }
}

#[async_trait::async_trait]
impl RemoteAuthorization for TeamAuthorization {
    async fn bearer(&self, _server: Uuid) -> Result<Option<Bearer>, McpError> {
        self.bearer_after(None).await
    }

    async fn rejected(
        &self,
        _server: Uuid,
        _www_authenticate: &str,
    ) -> Result<Option<Bearer>, McpError> {
        self.rejected_sent(_server, None, _www_authenticate).await
    }

    async fn rejected_sent(
        &self,
        _server: Uuid,
        sent: Option<&Bearer>,
        _www_authenticate: &str,
    ) -> Result<Option<Bearer>, McpError> {
        match sent {
            Some(sent) => self.bearer_after(Some(sent.generation())).await,
            None => Err(McpError::Unauthorized),
        }
    }

    async fn insufficient_scope(&self, _server: Uuid, _www_authenticate: &str) {
        tracing::warn!(
            connector = self.stand_in.connector.as_str(),
            "a team connector answered insufficient_scope; an admin must sign it in again"
        );
    }

    async fn insufficient_scope_sent(
        &self,
        server: Uuid,
        sent: Option<&Bearer>,
        www_authenticate: &str,
    ) {
        self.insufficient_scope(server, www_authenticate).await;
        if let Some(sent) = sent {
            self.owner
                .scope_refused(
                    &self.stand_in.organization,
                    &self.stand_in.connector,
                    sent.generation(),
                )
                .await;
        }
    }
}
