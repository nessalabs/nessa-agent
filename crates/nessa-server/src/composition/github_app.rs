use std::sync::Arc;

use nessa_gateway_work::github::RsaAppJwt;
use nessa_github::application::GithubApp;
use nessa_github::application::GithubAppApi;
use nessa_github_access::AppInstallationTokens;
use nessa_github_access::{
    AppRegistrations, GithubAppRegistry, GithubInstallationTokens, RegistrationSite,
};
use nessa_github_https::GithubHttps;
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
        let app = configured_app()?;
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
            Arc::new(nessa_gateway_work::github::RunTasks),
        )
    }
}

/// The GitHub App this run uses: the released one, or the one
/// `NESSA_GITHUB_APP` describes. `None`, logged, when that file is unusable.
pub(super) fn configured_app() -> Option<GithubApp> {
    match std::env::var_os("NESSA_GITHUB_APP") {
        None => Some(GithubApp::released()),
        Some(path) => match std::fs::read(&path).map(|bytes| GithubApp::parse(&bytes)) {
            Ok(Ok(app)) => Some(app),
            Ok(Err(problem)) => {
                tracing::error!(
                    ?problem,
                    "GitHub sign-in is off this run: NESSA_GITHUB_APP does not describe an app"
                );
                None
            }
            Err(error) => {
                tracing::error!(%error, "GitHub sign-in is off this run: NESSA_GITHUB_APP could not be read");
                None
            }
        },
    }
}
