use std::{
    path::Path,
    sync::{Arc, OnceLock},
    time::Duration,
};

use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_conversation::{
    application::{
        background_tasks::BackgroundRunner, ConversationService, Environments, OrgSandboxes,
    },
    infrastructure::{
        background_tasks::RoutedBackgroundTasks, CedarConversationAccessPolicy,
        OrgSandboxEnvironments,
    },
};
use nessa_deployment::application::Scheduler;
use nessa_deployment::{CellId, DeploymentId};
use nessa_gateway::{
    core::served_origin::ServedOrigin,
    env::{Environment, SandboxProviderConfig},
    sandbox_runner::{
        router, CedarEgressHosts, GitConnectorRefusal, GitConnectors, GitCredentialSource,
        HubTiming, NoGithubInstallations, NoModelAccounts, OrgSandboxService, RunTiming, RunnerHub,
        SandboxConversation, SandboxConversations, SandboxRuns, TeamGitCredentials,
        SANDBOX_RUNNER_PATH,
    },
};
use nessa_sandbox::{
    application::{
        sandbox_root_ca, wall_clock, AdoptionConfig, Budgets, ControllerParts, ControllerTerm,
        EgressAllowSet, EgressError, MeteredAudit, MeteredProvider, NativeSnapshots,
        ProfileGitHosts, RunnerAdmission, RunnerTokens, SandboxController, SandboxMeter,
        SandboxProvider, SandboxSecrets, SpecTemplate,
    },
    infrastructure::{
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider},
        write_test_root, FileSnapshotBlobs, MemorySandboxAudit, SecretWorkloadIssuer,
        SqlSandboxStore, StoredSecrets,
    },
    EgressRule, HostName, ImageRef, SandboxSize,
};

use super::leader::{Leader, SANDBOXES};
use super::sandbox_meter::SandboxTelemetry;
use super::stores::secrets::DeploymentSecrets;
use crate::core::RunError;

const LOCAL: &str = "local";
const NO_MODEL_EGRESS: &str = "https://egress.invalid";
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const SNAPSHOT_MAX_BYTES: u64 = 256 * 1024 * 1024;

pub(crate) struct LeaderSandboxes {
    controller: Arc<SandboxController>,
    hub: Arc<RunnerHub>,
    runs: Arc<SandboxRuns>,
    conversations: Arc<LateConversations>,
    sweep_every: Duration,
}

#[derive(Default)]
struct LateConversations(OnceLock<ConversationService>);

#[async_trait]
impl SandboxConversations for LateConversations {
    async fn conversation(
        &self,
        conversation: &str,
    ) -> Result<Option<SandboxConversation>, EgressError> {
        let service = self
            .0
            .get()
            .ok_or_else(|| EgressError("conversations are not composed yet".to_owned()))?;
        let record = service
            .sandbox_record(conversation)
            .await
            .map_err(|error| EgressError(error.to_string()))?;
        Ok(record.map(|record| SandboxConversation {
            owner: record.owner().clone(),
            app_namespace: record.app_namespace().clone(),
            deleted: record.deletion().is_some(),
        }))
    }
}

impl LateConversations {
    fn service(&self) -> Result<&ConversationService, EgressError> {
        self.0
            .get()
            .ok_or_else(|| EgressError("conversations are not composed yet".to_owned()))
    }
}

fn conversation_id(
    conversation: &str,
) -> Option<nessa_protocol::conversation::domain::ConversationId> {
    nessa_protocol::conversation::domain::ConversationId::new(conversation).ok()
}

#[async_trait]
impl ProfileGitHosts for LateConversations {
    async fn github_hosts(&self, conversation: &str) -> Result<Vec<HostName>, EgressError> {
        let service = self.service()?;
        let Some(id) = conversation_id(conversation) else {
            return Ok(Vec::new());
        };
        let hosts = service
            .github_hosts(&id)
            .await
            .map_err(|error| EgressError(error.to_string()))?;
        Ok(hosts
            .iter()
            .filter_map(|host| HostName::new(host).ok())
            .collect())
    }
}

#[async_trait]
impl GitConnectors for LateConversations {
    async fn installation(
        &self,
        conversation: &str,
        host: &str,
    ) -> Result<u64, GitConnectorRefusal> {
        let service = self
            .service()
            .map_err(|_| GitConnectorRefusal::Unavailable)?;
        let id = conversation_id(conversation).ok_or(GitConnectorRefusal::NoProfileConnector)?;
        service
            .github_installation(&id, host)
            .await
            .map_err(|error| match error {
                nessa_conversation::application::ConversationError::Unavailable
                | nessa_conversation::application::ConversationError::Audit => {
                    GitConnectorRefusal::Unavailable
                }
                _ => GitConnectorRefusal::NoProfileConnector,
            })
    }
}

fn failed(what: &str) -> impl Fn(String) -> RunError + '_ {
    move |error| RunError::Agent(format!("org sandboxes: {what}: {error}"))
}

pub(crate) fn ensure_root(secrets: &dyn SandboxSecrets) -> Result<(), String> {
    let rooted = secrets
        .read(&sandbox_root_ca())
        .map_err(|error| error.to_string())?;
    if rooted.is_none() {
        write_test_root(secrets).map_err(|error| format!("{error:?}"))?;
    }
    Ok(())
}

impl LeaderSandboxes {
    pub(crate) fn compose(
        config: &Environment,
        leader: &Leader,
        organization: OrganizationId,
        deployment_secrets: Option<&DeploymentSecrets>,
        github_app: Option<&super::github_app::TeamGithubApp>,
        telemetry: nessa_telemetry::Telemetry,
    ) -> Result<Option<Arc<Self>>, RunError> {
        let Some(SandboxProviderConfig::LocalProcess {
            runner,
            runner_address,
            timing,
        }) = config.sandbox_provider()
        else {
            return Ok(None);
        };
        if config.port == 0 {
            return Err(failed("runner address")(
                "a local-process sandbox needs a fixed NESSA_PORT".to_owned(),
            ));
        }
        let (runner_url, leader_host, leader_port) = match runner_address {
            Some(address) => (address.url.clone(), address.host.clone(), address.port),
            None => (
                format!("ws://{}{SANDBOX_RUNNER_PATH}", config.listen_addr()),
                config.bind_host.clone(),
                config.port,
            ),
        };
        let namespace = config
            .namespace()
            .ok_or_else(|| failed("data root")("no namespace".to_owned()))?;
        let store = leader
            .sql(&SANDBOXES)
            .ok_or_else(|| failed("store")("the sandboxes store is not open".to_owned()))?;
        let deployment = match config.shared_deployment() {
            Some(shared) => shared.deployment.clone(),
            None => {
                DeploymentId::new(LOCAL).map_err(|error| failed("deployment")(error.to_string()))?
            }
        };
        let cell = CellId::new(LOCAL).map_err(|error| failed("cell")(error.to_string()))?;
        let deployment_secrets = deployment_secrets
            .ok_or_else(|| failed("secrets")("the secrets store is not open".to_owned()))?;
        let secrets = deployment_secrets.sandbox_secrets();
        ensure_root(secrets.as_ref()).map_err(failed("workload root"))?;
        let meter: Arc<dyn SandboxMeter> = Arc::new(SandboxTelemetry::new(telemetry));
        let provider: Arc<dyn SandboxProvider> = Arc::new(local_provider(
            &namespace.join("sandboxes"),
            runner,
            secrets.clone(),
        )?);
        let audit = MemorySandboxAudit::new();
        let conversations = Arc::new(LateConversations::default());
        let policy = CedarConversationAccessPolicy::new().map_err(failed("egress policy"))?;
        let defaults = Budgets::default();
        let controller = Arc::new(SandboxController::new(ControllerParts {
            term: ControllerTerm {
                epoch: leader.epoch(),
                store: leader.store_incarnation(),
                deployment: deployment.clone(),
                cell: cell.clone(),
            },
            store: Arc::new(SqlSandboxStore::new(store.store)),
            provider: Arc::new(MeteredProvider::new(
                provider.clone(),
                meter.clone(),
                wall_clock(),
            )),
            secrets: secrets.clone(),
            tokens: RunnerTokens::new(deployment_secrets.runner_tokens(), deployment, cell),
            egress: EgressAllowSet::new(
                conversations.clone(),
                Arc::new(CedarEgressHosts::new(
                    organization,
                    conversations.clone(),
                    Arc::new(policy),
                )),
                Arc::new(audit.clone()),
            ),
            uploads: Arc::new(NativeSnapshots),
            template: SpecTemplate {
                image: ImageRef {
                    repository: "local/nessa-sandbox".to_owned(),
                    digest: [0; 32],
                },
                size: SandboxSize {
                    vcpu_milli: 1000,
                    memory_mib: 1024,
                    disk_gib: 1,
                },
                runner_url,
                outside: vec![EgressRule::Allow {
                    host: HostName::new(&leader_host)
                        .map_err(|error| failed("leader host")(error.to_string()))?,
                    port: leader_port,
                }],
            },
            budgets: Budgets {
                wake: timing.wake.unwrap_or(defaults.wake),
                lost_runner: timing.lost_runner.unwrap_or(defaults.lost_runner),
            },
            clock: wall_clock(),
            audit: Arc::new(MeteredAudit::new(
                audit.clone(),
                meter,
                provider.capabilities().kind,
                wall_clock(),
            )),
        }));
        controller
            .acquire()
            .map_err(|error| failed("acquire")(format!("{error:?}")))?;
        let admission = Arc::new(RunnerAdmission::new(
            controller.clone(),
            Arc::new(SecretWorkloadIssuer::new(secrets)),
            AdoptionConfig {
                proxy: NO_MODEL_EGRESS.to_owned(),
                idle_report_ms: 30_000,
            },
        ));
        let run_defaults = RunTiming::default();
        let runs = SandboxRuns::new(
            controller.clone(),
            Arc::new(audit),
            RunTiming {
                idle_sleep: timing.idle_sleep.unwrap_or(run_defaults.idle_sleep),
                ..run_defaults
            },
        );
        let git: Arc<dyn GitCredentialSource> = match github_app {
            Some(app) => Arc::new(TeamGitCredentials::new(
                conversations.clone(),
                app.tokens.clone(),
            )),
            None => Arc::new(NoGithubInstallations),
        };
        let hub = Arc::new(RunnerHub::new(
            admission,
            Arc::new(NoModelAccounts),
            git,
            runs.clone(),
            HubTiming::default(),
        ));
        runs.attach(&hub);
        Ok(Some(Arc::new(Self {
            controller,
            hub,
            runs,
            conversations,
            sweep_every: timing.sweep.unwrap_or(SWEEP_EVERY),
        })))
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    fn service(&self) -> Arc<dyn OrgSandboxes> {
        Arc::new(OrgSandboxService(self.runs.clone()))
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn environments(&self, environments: Environments) -> Environments {
        let service = self.service();
        environments.with_sandboxes(
            service.clone(),
            Arc::new(OrgSandboxEnvironments::new(service)),
        )
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn background(&self, local: Arc<dyn BackgroundRunner>) -> Arc<dyn BackgroundRunner> {
        Arc::new(RoutedBackgroundTasks::new(local, self.service()))
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn attach(&self, service: &ConversationService) {
        let _ = self.conversations.0.set(service.clone());
    }

    pub(crate) fn router(&self, served: ServedOrigin) -> axum::Router {
        router(self.hub.clone(), served)
    }

    pub(crate) fn run(&self, scheduler: &Arc<dyn Scheduler>) {
        let runs = self.runs.clone();
        scheduler.spawn(
            "sandbox_runs",
            Box::pin(async move { runs.maintain().await }),
        );
        let controller = self.controller.clone();
        let hub = self.hub.clone();
        let sweep_every = self.sweep_every;
        scheduler.spawn(
            "sandbox_sweep",
            Box::pin(async move {
                loop {
                    if let Err(error) = controller.sweep(hub.as_ref()).await {
                        tracing::warn!(?error, "the sandbox sweep did not finish");
                    }
                    nessa_timer::clock::sleep(sweep_every).await;
                }
            }),
        );
        if let Some(service) = self.conversations.0.get().cloned() {
            scheduler.spawn(
                "sandbox_changes",
                Box::pin(async move { service.run_sandbox_changes().await }),
            );
        }
    }
}

pub(crate) fn provider(
    config: &Environment,
    deployment_secrets: Option<&DeploymentSecrets>,
) -> Result<Option<Arc<dyn nessa_sandbox::application::SandboxProvider>>, RunError> {
    let Some(SandboxProviderConfig::LocalProcess { runner, .. }) = config.sandbox_provider() else {
        return Ok(None);
    };
    let namespace = config
        .namespace()
        .ok_or_else(|| failed("data root")("no namespace".to_owned()))?;
    let secrets = deployment_secrets
        .ok_or_else(|| failed("secrets")("the secrets store is not open".to_owned()))?
        .sandbox_secrets();
    Ok(Some(Arc::new(local_provider(
        &namespace.join("sandboxes"),
        runner,
        secrets,
    )?)))
}

fn local_provider(
    root: &Path,
    runner: &Path,
    secrets: Arc<dyn SandboxSecrets>,
) -> Result<LocalProcessProvider, RunError> {
    let blobs = FileSnapshotBlobs::new(root.join("snapshots"))
        .map_err(|error| failed("snapshots")(format!("{error:?}")))?;
    LocalProcessProvider::new(
        LocalProcessConfig {
            root: root.to_path_buf(),
            snapshot_max_bytes: SNAPSHOT_MAX_BYTES,
        },
        Arc::new(ChildRunners::new(runner)),
        Arc::new(StoredSecrets(secrets)),
        Arc::new(blobs),
    )
    .map_err(|error| failed("provider")(format!("{error:?}")))
}
