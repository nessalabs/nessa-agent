use super::{Capture, FileIdentity, HostLaunch, HostProgram};
use nessa_catalog::application::CatalogService;
use nessa_gateway_machines::agents::{application::AgentProbe, domain::SignInVersion};
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_types::agents::AgentId;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Semaphore;

#[derive(PartialEq, Eq)]
pub(super) struct Runtime {
    cli: PathBuf,
    identity: FileIdentity,
    sign_in: SignInVersion,
    capture: Capture,
}

#[async_trait::async_trait]
pub(in crate::composition) trait ModelDiscovery: Send + Sync {
    async fn choices(&self, agent: AgentId, cli: &Path, capture: &Capture) -> Option<ModelChoices>;
}

pub(in crate::composition) struct Discovery {
    pub agent: AgentId,
    pub sign_in: Arc<dyn AgentProbe>,
    pub host: HostLaunch,
    pub catalog: Arc<CatalogService>,
    pub models: Box<dyn ModelDiscovery>,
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
        let permit = reads.clone().try_acquire_owned().ok()?;
        let read = nessa_telemetry::blocking(move || {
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
    async fn publish(&self, choices: Option<ModelChoices>) -> bool {
        let catalog = self.catalog.clone();
        let agent = self.agent;
        match nessa_telemetry::blocking(move || catalog.replace_choices(agent, choices)).await {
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
                    let choices = self
                        .models
                        .choices(self.agent, &runtime.cli, &runtime.capture)
                        .await;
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
