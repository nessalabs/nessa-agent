use nessa_auth::domain::OrganizationId;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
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
    Unknown,
}
