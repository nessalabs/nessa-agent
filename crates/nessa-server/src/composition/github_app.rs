use std::sync::Arc;

use crate::github::application::{
    AppRegistrations, GithubAppApi, GithubAppRegistry, GithubInstallationTokens, RegistrationSite,
};
use crate::github::infrastructure::{AppInstallationTokens, GithubHttps, RsaAppJwt};
use url::Url;

#[derive(Clone)]
pub(crate) struct TeamGithubApp {
    api: Arc<dyn GithubAppApi>,
    registry: Arc<dyn GithubAppRegistry>,
    pub(crate) tokens: Arc<dyn GithubInstallationTokens>,
    github: Url,
}

impl TeamGithubApp {
    pub(crate) fn compose(
        secrets: Option<&super::stores::secrets::DeploymentSecrets>,
    ) -> Option<Self> {
        let registry: Arc<dyn GithubAppRegistry> = Arc::new(secrets?.clone());
        #[cfg(unix)]
        let app = super::github::configured_app()?;
        #[cfg(not(unix))]
        let app = crate::github::infrastructure::GithubApp::released();
        let github = app.web_url.clone();
        let api: Arc<dyn GithubAppApi> = Arc::new(GithubHttps::new(app)?);
        let tokens = Arc::new(AppInstallationTokens::new(
            api.clone(),
            registry.clone(),
            Arc::new(RsaAppJwt),
        ));
        Some(Self {
            api,
            registry,
            tokens,
            github,
        })
    }

    pub(crate) fn registrations(
        &self,
        origin: Url,
        audit: Arc<dyn nessa_mcp_authorization::application::team_credentials::TeamCredentialAudit>,
    ) -> Arc<AppRegistrations> {
        AppRegistrations::new(
            RegistrationSite {
                origin,
                github: self.github.clone(),
            },
            self.api.clone(),
            self.registry.clone(),
            audit,
        )
    }
}
