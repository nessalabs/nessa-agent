//! The GitHub sign-in, composed once per run: the Nessa GitHub App, GitHub
//! over HTTPS, its encrypted app-session vault entry and audit, and the gateway
//! broker and live-event relay that use it.
use std::{path::Path, sync::Arc};

use super::github_live::RelayEvents;
use super::local_auth::{conversation_root, SystemClock};
use crate::github_relay::application::LiveEvents as Relay;
use crate::timer::TokioTimer;
use nessa_gateway_work::github::{DurableGithubAudit, Github, GithubTokenVault, LiveEvents};
use nessa_github_access::GithubConnections;
use nessa_github_https::GithubHttps;

pub(super) struct GithubComposition {
    pub(super) connections: Arc<GithubConnections>,
    pub(super) install_url: String,
    pub(super) live: Option<Arc<Relay>>,
}

impl GithubComposition {
    pub(super) fn answered(&self) -> Github {
        Github {
            connections: self.connections.clone(),
            install_url: self.install_url.clone(),
            live: self
                .live
                .clone()
                .map(|relay| Arc::new(RelayEvents(relay)) as Arc<dyn LiveEvents>),
        }
    }
}

/// The sign-in kept under `namespace`, or `None` — logged — when the app
/// override cannot be read or no HTTP client can be built. Without it the
/// github methods answer `github_not_configured` and agents are given no
/// GitHub sign-in.
pub(super) async fn compose(
    namespace: &Path,
    environment: &crate::env::Environment,
    vault: Arc<nessa_vault::application::Vault>,
) -> Option<GithubComposition> {
    if nessa_gateway_work::github::remove_plaintext_sign_in(namespace.join("github"))
        .await
        .is_err()
    {
        tracing::error!("a plaintext GitHub sign-in could not be removed");
        return None;
    }
    let app = super::github_app::configured_app()?;
    let install_url = app.install_url();
    let Some(api) = GithubHttps::new(app.clone()) else {
        tracing::error!("GitHub sign-in is off this run: no HTTPS client could be built");
        return None;
    };
    let secret = nessa_vault::application::VaultSecret::new(
        vault.clone(),
        nessa_vault::domain::EntryName::new("github-sign-in").expect("static vault entry"),
    );
    let connections = Arc::new(
        GithubConnections::load(
            Arc::new(api),
            Arc::new(nessa_gateway_work::github::GithubVaultAccess(vault.clone())),
            Arc::new(GithubTokenVault::new(
                namespace.join("github"),
                Arc::new(secret),
            )),
            Arc::new(DurableGithubAudit::new(
                conversation_root(namespace).join("audit").join("github"),
                Arc::new(SystemClock),
            )),
            Arc::new(TokioTimer::new()),
            Arc::new(nessa_gateway_work::github::RunTasks),
        )
        .await,
    );
    let live = if crate::github_relay::infrastructure::relay_configuration(environment.stage)
        .is_ok_and(|relay| relay.client_id == app.client_id && relay.app_slug == app.slug)
    {
        match (
            super::github_relay::http(),
            super::github_relay::store(environment, vault),
        ) {
            (Ok(http), Ok(store)) => Some(Arc::new(Relay::new(
                Arc::new(
                    crate::github_relay::infrastructure::ConnectedGithubCredentials::new(
                        http,
                        connections.clone(),
                        app,
                    ),
                ),
                store,
            ))),
            _ => None,
        }
    } else {
        None
    };
    Some(GithubComposition {
        connections,
        install_url,
        live,
    })
}
