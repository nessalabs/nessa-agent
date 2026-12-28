use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_mcp_authorization::application::team_connectors::{ConnectorId, TeamConnector};
use nessa_mcp_authorization::application::team_owner::{
    TeamAuthorize, TeamAuthorizeRefusal, TeamConnectorOwner, TeamConnectorStatus, TeamRevoke,
};
use nessa_mcp_authorization::application::RecordFailure;
use nessa_mcp_authorization::domain::RetireTicket;

#[async_trait]
pub trait ConnectorSignIns: Send + Sync {
    fn ticket(&self) -> RetireTicket;

    async fn status(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
    ) -> TeamConnectorStatus;

    async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
        request: &str,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal>;

    async fn revoke_once(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
        request: &str,
    ) -> Result<TeamRevoke, RecordFailure>;

    async fn remove(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
    ) -> Result<TeamRevoke, RecordFailure>;
}

#[async_trait]
impl ConnectorSignIns for TeamConnectorOwner {
    fn ticket(&self) -> RetireTicket {
        TeamConnectorOwner::ticket(self)
    }

    async fn status(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
    ) -> TeamConnectorStatus {
        TeamConnectorOwner::status(self, organization, connector).await
    }

    async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
        request: &str,
        ticket: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        TeamConnectorOwner::authorize(self, organization, connector, request, ticket, initiator)
            .await
    }

    async fn revoke_once(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
        request: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        TeamConnectorOwner::revoke_once(self, organization, connector, initiator, request).await
    }

    async fn remove(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        initiator: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        TeamConnectorOwner::remove(self, organization, connector, initiator).await
    }
}
