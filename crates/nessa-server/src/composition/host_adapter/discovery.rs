use super::{AgentRuntime, Capture, FileIdentity, HostAdapter, HostLaunch, HostProgram};
use crate::agents::{application::AgentCredentialSource, infrastructure::LaunchedProvider};
use crate::composition::agent::{discovery_config, AgentsConfig};
use nessa_catalog::application::CatalogService;
use nessa_gateway::agents::{application::AgentProbe, domain::SignInVersion};
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_sdk::infrastructure::acp::vendors::discovery::LocalDiscovery;
use nessa_types::agents::{launch::OpeningGate, AgentId};
use std::{path::PathBuf, sync::Arc, time::Duration};

#[derive(PartialEq, Eq)]
struct Runtime {
    cli: PathBuf,
    identity: FileIdentity,
    sign_in: Option<SignInVersion>,
    capture: Capture,
}

pub(in crate::composition) struct Discovery {
    pub agent: AgentId,
    pub runtime: AgentRuntime,
    pub config: AgentsConfig,
    pub sign_in: Arc<dyn AgentProbe>,
    pub credentials: Arc<dyn AgentCredentialSource>,
    pub host: HostLaunch,
    pub catalog: Arc<CatalogService>,
    pub gate: Arc<dyn OpeningGate>,
}

impl Discovery {
    async fn runtime(&self) -> Option<Runtime> {
        let probe = self.sign_in.clone();
        let agent = self.agent;
        let sign_in = tokio::task::spawn_blocking(move || probe.sign_in_version(agent))
            .await
            .ok()?;
        let HostProgram::Ready(cli) = self.host.program(self.agent) else {
            return None;
        };
        let capture = self.host.environment.current();
        let admitted = self
            .host
            .check(
                self.agent,
                &cli,
                Some(&capture),
                &self.host.catalog.admission(),
            )
            .ok()?;
        Some(Runtime {
            cli,
            identity: admitted.identity,
            sign_in,
            capture,
        })
    }

    async fn probe(&self, runtime: &Runtime) -> Option<ModelChoices> {
        let adapter = HostAdapter::new(
            self.agent,
            &self.runtime,
            runtime.cli.clone(),
            &self.host,
            &runtime.capture,
        )
        .ok()?;
        let cli = self.host.use_of(
            self.agent,
            runtime.cli.clone(),
            runtime.cli.clone(),
            &runtime.capture,
            None,
        );
        let config = discovery_config(self.agent, &runtime.capture, &self.config, adapter);
        LaunchedProvider::discover(
            LocalDiscovery {
                agent: self.agent,
                config,
                cli: &cli,
                gate: self.gate.as_ref(),
            },
            self.credentials.clone(),
        )
        .await
    }

    async fn publish(&self, choices: Option<ModelChoices>) -> bool {
        let catalog = self.catalog.clone();
        let agent = self.agent;
        match tokio::task::spawn_blocking(move || catalog.replace_choices(agent, choices)).await {
            Ok(Ok(_)) => return true,
            Ok(Err(error)) => {
                tracing::warn!(agent=agent.name(),%error,"model discovery publication refused")
            }
            Err(error) => tracing::warn!(%error,"model discovery refresh failed"),
        }
        false
    }

    pub async fn follow(self) {
        let mut changes = self.host.runtimes().changes();
        let mut cached = None;
        let mut refresh = true;
        let mut deadline = nessa_timer::clock::now();
        loop {
            let current = self.runtime().await;
            if current != cached {
                if cached.is_some() && !self.publish(None).await {
                    nessa_timer::clock::sleep(Duration::from_secs(30)).await;
                    continue;
                }
                cached = current;
                refresh = true;
            }
            if refresh {
                if let Some(runtime) = &cached {
                    let choices = self.probe(runtime).await;
                    if cached != self.runtime().await {
                        continue;
                    }
                    if !self.publish(choices).await {
                        nessa_timer::clock::sleep(Duration::from_secs(30)).await;
                        continue;
                    }
                }
                refresh = false;
                deadline = nessa_timer::clock::now() + Duration::from_secs(900);
            }
            tokio::select! {
                _=nessa_timer::clock::sleep(Duration::from_secs(30))=>{},
                result=changes.changed()=>if result.is_err(){return;},
                _=nessa_timer::clock::sleep_until(deadline)=>refresh=true,
            }
        }
    }
}
