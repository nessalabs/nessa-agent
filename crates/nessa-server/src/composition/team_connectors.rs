use crate::core::RunError;
use nessa_auth::domain::OrganizationId;
use nessa_conversation::application::ConversationService;
use nessa_deployment::application::each_run;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_host::env::Environment;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_mcp_authorization::application::team_credentials::ConnectorPresence;
use nessa_mcp_authorization::application::team_owner::{ConsentSite, TeamConnectorOwner};
use nessa_mcp_authorization::application::RecordFailure;
use nessa_mcp_authorization::infrastructure::central_callback::{
    OneDeployment, RoutedCallbackHost,
};
use nessa_mcp_authorization::infrastructure::connector_credentials::{
    KeySeal, SqlConnectorCredentials,
};
use nessa_mcp_authorization::infrastructure::{FileAuthorizationAudit, HttpsOAuth};
use nessa_timer::{OsEntropy, SystemWallClock};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use url::Url;

pub(crate) const LOCAL_DEPLOYMENT: &str = "local";
const SWEEP_EVERY: Duration = Duration::from_secs(60);

struct Registered(Arc<ConversationService>);

#[async_trait::async_trait]
impl ConnectorPresence for Registered {
    async fn present(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<bool, RecordFailure> {
        let present = self.0.connector_present(organization, connector).await;
        present.map_err(|_| RecordFailure::Unavailable)
    }
}

pub(crate) async fn compose(
    product: ProductRouteState,
    leader: &super::leader::Leader,
    config: &Environment,
    bound: SocketAddr,
    secrets: Option<&super::stores::secrets::DeploymentSecrets>,
    github_app: Option<&super::github_app::TeamGithubApp>,
) -> Result<ProductRouteState, RunError> {
    let product = connect(product, leader, config, bound, secrets, github_app).await?;
    let team = super::areas::team(&product);
    Ok(product.with_areas(team))
}

async fn connect(
    product: ProductRouteState,
    leader: &super::leader::Leader,
    config: &Environment,
    bound: SocketAddr,
    secrets: Option<&super::stores::secrets::DeploymentSecrets>,
    github_app: Option<&super::github_app::TeamGithubApp>,
) -> Result<ProductRouteState, RunError> {
    if !leader.is_local() {
        return Ok(product);
    }
    let Some(opened) = leader.sql(&super::leader::CONNECTOR_CREDENTIALS) else {
        return Ok(product);
    };
    let directory = opened.place.parent().ok_or_else(|| {
        RunError::Authentication("connector credentials have no directory".into())
    })?;
    let audit = Arc::new(FileAuthorizationAudit::new(
        directory.join("connector-audit.jsonl"),
    ));
    let Some(secrets) = secrets else {
        return Ok(product);
    };
    let seal = match secrets.connector_row_key().await {
        Ok(key) => KeySeal::new(key.expose()).ok(),
        Err(error) => {
            tracing::warn!(error = %error, "the connector credential key could not be read");
            None
        }
    };
    let Some(seal) = seal else {
        tracing::warn!("team connectors are off: their credential key is unusable");
        return Ok(product);
    };
    let http = if leader.is_local() {
        HttpsOAuth::new()
    } else {
        HttpsOAuth::hosted()
    };
    let Some(http) = http else {
        tracing::warn!(
            "the HTTPS client for connector sign-in could not be built; team connectors are off"
        );
        return Ok(product);
    };
    let origin = match config.public_origin() {
        Some(public) => Url::parse(public.as_str()),
        None => Url::parse(&format!("http://{}", loopback(bound))),
    }
    .map_err(|error| RunError::Authentication(format!("consent origin: {error}")))?;
    let site = ConsentSite {
        deployment: LOCAL_DEPLOYMENT.into(),
        origin,
    };
    let owner = Arc::new(TeamConnectorOwner::new(
        Arc::new(SqlConnectorCredentials::new(opened.store, Arc::new(seal))),
        Arc::new(http),
        Arc::new(SystemWallClock),
        Arc::new(OsEntropy),
        audit.clone(),
        site.clone(),
    ));
    if let Some(service) = product.conversation.service.clone() {
        let sweeps = (owner.clone(), Arc::new(Registered(service)));
        leader.scheduler().keep(
            "team_connector_sweep",
            each_run(sweeps, |(owner, presence)| async move {
                loop {
                    owner.sweep(presence.clone()).await;
                    nessa_timer::clock::sleep(SWEEP_EVERY).await;
                }
            }),
        );
    }
    let host = Arc::new(RoutedCallbackHost::new(
        site.redirect_uri(),
        Arc::new(OneDeployment::new(LOCAL_DEPLOYMENT, owner.clone())),
    ));
    let product = product.with_team_connectors(owner, host);
    Ok(match github_app {
        Some(app) => product.with_github_app(
            app.registrations(site.origin.clone(), audit),
            app.tokens.clone(),
        ),
        None => product,
    })
}

fn loopback(bound: SocketAddr) -> SocketAddr {
    let ip = match bound.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, bound.port())
}
