use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_people::methods::{GithubAppRead, GithubAppRegister};
use nessa_contract_people::methods::{GithubAppReadError, GithubAppRegisterError};
use nessa_contract_people::shapes::{
    GithubAppReadParams, GithubAppReadResult, GithubAppRegisterParams, GithubAppRegisterResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github_access::{
    AppRegistrations, Begun, GithubInstallationTokens, Initiated, InstallationFailure,
    RegistryFailure,
};
use nessa_mcp_authorization::application::team_connectors::ConnectorKind;

use super::refusals::FromTeam;
use super::{initiator, well_formed, TeamArea};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredApp {
    pub app_id: u64,
    pub slug: String,
    pub owner: String,
    pub install_url: String,
}

#[async_trait]
pub trait TeamGithub: Send + Sync {
    async fn app(&self) -> Result<Option<RegisteredApp>, RegistryFailure>;

    fn register(
        &self,
        initiated: Initiated,
        github_organization: Option<String>,
        now_ms: u64,
    ) -> Option<Begun>;

    async fn installed(&self, installation: u64) -> Result<ConnectorKind, InstallationFailure>;
}

pub struct OrganizationApp {
    pub registrations: Arc<AppRegistrations>,
    pub tokens: Arc<dyn GithubInstallationTokens>,
}

#[async_trait]
impl TeamGithub for OrganizationApp {
    async fn app(&self) -> Result<Option<RegisteredApp>, RegistryFailure> {
        let site = self.registrations.site();
        let app = self.registrations.registry().read().await?;
        Ok(app.map(|app| RegisteredApp {
            install_url: site.install_url(&app.slug),
            app_id: app.app_id,
            slug: app.slug,
            owner: app.owner,
        }))
    }

    fn register(
        &self,
        initiated: Initiated,
        github_organization: Option<String>,
        now_ms: u64,
    ) -> Option<Begun> {
        self.registrations
            .begin(initiated, github_organization, now_ms)
    }

    async fn installed(&self, installation: u64) -> Result<ConnectorKind, InstallationFailure> {
        let facts = self.tokens.installation(installation).await?;
        let host = self.registrations.site().git_host();
        Ok(ConnectorKind::GithubApp {
            app: facts.app_id,
            installation,
            host: host.ok_or(InstallationFailure::Unavailable)?,
        })
    }
}

#[async_trait]
impl Handle<GithubAppRead> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: GithubAppReadParams,
    ) -> Result<GithubAppReadResult, Refused<GithubAppReadError>> {
        let unavailable = || Refused::Because(GithubAppReadError::GithubAppUnavailable);
        let github = self.github.as_deref().ok_or_else(unavailable)?;
        let registry = self.registry()?;
        let asking = self.asking(caller).await?;
        let allowed = registry.may_manage_github_app(asking.who()).await;
        allowed.map_err(GithubAppReadError::refused)?;
        let app = github.app().await.map_err(|_| unavailable())?;
        let registered = app.is_some();
        let [slug, owner, install_url] = match &app {
            Some(app) => [&app.slug, &app.owner, &app.install_url].map(|text| Some(text.clone())),
            None => [None, None, None],
        };
        Ok(GithubAppReadResult {
            registered,
            app_id: app.map(|app| app.app_id),
            slug,
            owner,
            install_url,
        })
    }
}

#[async_trait]
impl Handle<GithubAppRegister> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GithubAppRegisterParams,
    ) -> Result<GithubAppRegisterResult, Refused<GithubAppRegisterError>> {
        let unavailable = || Refused::Because(GithubAppRegisterError::GithubAppUnavailable);
        let github = self.github.as_deref().ok_or_else(unavailable)?;
        let registry = self.registry()?;
        let _still_a_member = self.membership_held(caller).await?;
        let asking = self.asking(caller).await?;
        let allowed = registry.may_manage_github_app(asking.who()).await;
        allowed.map_err(GithubAppRegisterError::refused)?;
        if github.app().await.map_err(|_| unavailable())?.is_some() {
            return Ok(GithubAppRegisterResult {
                status: "registered".to_owned(),
                start_url: None,
                deadline_ms: None,
            });
        }
        let initiated = Initiated {
            organization_id: caller.organization().as_str().to_owned(),
            initiator: initiator(caller),
            request: params.request_id,
        };
        let now_ms = self.clock.unix_milliseconds();
        let begun = github.register(initiated, params.github_organization, now_ms);
        let begun = well_formed(begun)?;
        Ok(GithubAppRegisterResult {
            status: "pending".to_owned(),
            start_url: Some(begun.start_url),
            deadline_ms: Some(begun.deadline_ms),
        })
    }
}
