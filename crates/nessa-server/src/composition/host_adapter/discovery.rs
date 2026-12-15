use super::{AgentRuntime, Capture, FileIdentity, HostAdapter, HostLaunch, HostProgram};
use crate::agents::{application::AgentCredentialSource, infrastructure::LaunchedProvider};
use crate::composition::agent::{discovery_config, AgentsConfig};
use nessa_catalog::application::CatalogService;
use nessa_gateway::agents::{application::AgentProbe, domain::SignInVersion};
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_sdk::infrastructure::acp::vendors::discovery::LocalDiscovery;
use nessa_types::agents::{launch::OpeningGate, AgentId};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

#[derive(PartialEq, Eq)]
pub(super) struct Runtime {
    cli: PathBuf,
    identity: FileIdentity,
    sign_in: SignInVersion,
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

impl Runtime {
    pub(super) async fn observe(
        host: &HostLaunch,
        agent: AgentId,
        probe: Arc<dyn AgentProbe>,
        reads: &Arc<Semaphore>,
    ) -> Option<Self> {
        let HostProgram::Ready(cli) = host.program(agent) else {
            return None;
        };
        // A timed-out keychain read still holds its permit until the blocking call returns.
        let permit = reads.clone().try_acquire_owned().ok()?;
        let read = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            probe.sign_in_version(agent)
        });
        let sign_in = nessa_timer::clock::timeout(
            crate::composition::current_agent::RESOLUTION_DEADLINE,
            read,
        )
        .await
        .ok()?
        .ok()??;
        let capture = host.environment.current();
        let admitted = host
            .check(agent, &cli, Some(&capture), &host.catalog.admission())
            .ok()?;
        Some(Self {
            cli,
            identity: admitted.identity,
            sign_in,
            capture,
        })
    }
}

impl Discovery {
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
        let reads = Arc::new(Semaphore::new(1));
        let observe = || Runtime::observe(&self.host, self.agent, self.sign_in.clone(), &reads);
        let mut cached = None;
        let mut refresh = true;
        let mut deadline = nessa_timer::clock::now();
        loop {
            let current = observe().await;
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
                    if cached != observe().await {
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
