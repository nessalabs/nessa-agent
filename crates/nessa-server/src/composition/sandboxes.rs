use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnFactsRecord;
use nessa_auth::domain::OrganizationId;
use nessa_browser_sessions::served_origin::ServedOrigin;
use nessa_conversation::application::{
    background_tasks::BackgroundRunner, ConversationService, Environments, OrgSandboxes,
};
use nessa_conversation_local::mcp_servers::infrastructure::{Relay, StandInOrigin};
use nessa_conversation_stores::infrastructure::{
    background_tasks::RoutedBackgroundTasks, CedarConversationAccessPolicy, OrgSandboxEnvironments,
};
use nessa_deployment::application::{each_run, Scheduler, DEFAULT_LEASE_TTL};
use nessa_deployment::{CellId, DeploymentId};
use nessa_gateway_host::env::{Environment, SandboxProviderConfig, SandboxTimingConfig, Stage};
use nessa_model_egress::application::TokenMint;
use nessa_sandbox::{
    application::{
        wall_clock, AdoptionConfig, Budgets, ControllerParts, ControllerTerm, EgressAllowSet,
        EgressError, MeteredAudit, MeteredProvider, NativeSnapshots, ProfileGitHosts,
        RunnerAdmission, RunnerTokens, SandboxController, SandboxMeter, SandboxProvider,
        SandboxSecrets, SnapshotUploads, SpecTemplate, SweepChecks, TellingAudit,
    },
    infrastructure::{
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider},
        write_test_root, FileSnapshotBlobs, SecretWorkloadIssuer, SqlSandboxStore, StoredSecrets,
    },
    EgressRule, HostName, ImageRef, SandboxSize,
};
use nessa_sandbox_host::sandbox_runner::{
    router, CedarEgressHosts, GitConnectorRefusal, GitConnectors, GitCredentialSource, HubTiming,
    McpChannel, McpServing, McpStream, NoGithubInstallations, OrgSandboxService, RunTiming,
    RunnerHub, RunningTurnFacts, SandboxConversation, SandboxConversations, SandboxMcp,
    SandboxRuns, TeamGitCredentials, TeamTurnTokens, SANDBOX_RUNNER_PATH,
};

use super::leader::{Leader, SANDBOXES};
use super::sandbox_audit::DurableSandboxAudit;
use super::sandbox_meter::SandboxTelemetry;
use super::stores::secrets::DeploymentSecrets;
use crate::core::RunError;
use nessa_telemetry::Run;

const LOCAL: &str = "local";
const CELL_ID_ENV: &str = "NESSA_CELL_ID";
const SANDBOX_AUDIT_FILE: &str = "sandbox-audit.jsonl";
const NO_MODEL_EGRESS: &str = "https://egress.invalid";
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const SNAPSHOT_MAX_BYTES: u64 = 256 * 1024 * 1024;

pub(crate) struct LeaderSandboxes {
    controller: Arc<SandboxController>,
    hub: Arc<RunnerHub>,
    runs: Arc<SandboxRuns>,
    conversations: Arc<LateConversations>,
    sweep_every: Duration,
    mcp_stand_in: PathBuf,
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

fn conversation_id(conversation: &str) -> Option<nessa_session_view::domain::ConversationId> {
    nessa_session_view::domain::ConversationId::new(conversation).ok()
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

#[async_trait]
impl RunningTurnFacts for LateConversations {
    async fn facts(&self, conversation: &str, execution: &str) -> Option<TurnFactsRecord> {
        let service = self.0.get()?;
        service.running_turn_facts(conversation, execution).await
    }
}

fn failed(what: &str) -> impl Fn(String) -> RunError + '_ {
    move |error| RunError::Agent(format!("org sandboxes: {what}: {error}"))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RootSource {
    MadeHere,
    Imported,
}

impl RootSource {
    pub(crate) fn of(shared: bool, stage: Stage) -> Self {
        if shared && stage != Stage::Ci {
            Self::Imported
        } else {
            Self::MadeHere
        }
    }
}

pub(crate) fn ensure_root(secrets: &dyn SandboxSecrets, source: RootSource) -> Result<(), String> {
    use nessa_sandbox::infrastructure::StoredRoot;
    let rooted =
        nessa_sandbox::infrastructure::stored_root(secrets).map_err(|error| error.to_string())?;
    match (rooted, source) {
        (StoredRoot::Unrecorded(owed), RootSource::Imported) => Err(format!(
            "the sandbox root CA {} is stored but its import has no audit record yet; run `nessa deployment import-sandbox-ca --cert FILE --key FILE --if-absent` to write it",
            owed.fingerprint
        )),
        (StoredRoot::Absent, RootSource::MadeHere) => write_test_root(secrets)
            .map(|_| ())
            .map_err(|error| format!("{error:?}")),
        (StoredRoot::Absent, RootSource::Imported) => Err(
            "no sandbox root CA was imported; run `nessa deployment import-sandbox-ca --cert FILE --key FILE` first"
                .to_owned(),
        ),
        (_, _) => Ok(()),
    }
}

impl LeaderSandboxes {
    pub(crate) fn compose(
        config: &Environment,
        leader: &Leader,
        organization: OrganizationId,
        deployment_secrets: Option<&DeploymentSecrets>,
        revocations: Option<Arc<dyn nessa_model_egress::application::TurnRevocations>>,
        github_app: Option<&super::github_app::TeamGithubApp>,
        telemetry: nessa_telemetry::Telemetry,
    ) -> Result<Option<Arc<Self>>, RunError> {
        let Some(chosen) = config.sandbox_provider() else {
            return Ok(None);
        };
        if config.port == 0 {
            return Err(failed("runner address")(
                "an org sandbox needs a fixed NESSA_PORT".to_owned(),
            ));
        }
        let store = leader
            .sql(&SANDBOXES)
            .ok_or_else(|| failed("store")("the sandboxes store is not open".to_owned()))?;
        let deployment = match config.shared_deployment() {
            Some(shared) => shared.deployment.clone(),
            None => {
                DeploymentId::new(LOCAL).map_err(|error| failed("deployment")(error.to_string()))?
            }
        };
        let cell = cell_id_from_env(std::env::var(CELL_ID_ENV).ok())?;
        let deployment_secrets = deployment_secrets
            .ok_or_else(|| failed("secrets")("the secrets store is not open".to_owned()))?;
        let secrets = deployment_secrets.sandbox_secrets();
        ensure_root(
            secrets.as_ref(),
            RootSource::of(config.shared_deployment().is_some(), config.stage),
        )
        .map_err(failed("workload root"))?;
        let placed = Placed::choose(config, chosen, secrets.clone())?;
        let timing = placed.timing;
        let meter: Arc<dyn SandboxMeter> = Arc::new(SandboxTelemetry::new(telemetry));
        let provider = placed.provider.clone();
        let audit_path = sandbox_audit_path(config, leader, &store.place)?;
        let audit = DurableSandboxAudit::open(audit_path)
            .map_err(|error| failed("audit")(error.to_string()))?;
        tracing::info!(audit = %audit.path().display(), cell = %cell.as_str(), "sandbox controller durable audit active");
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
            uploads: placed.uploads.clone(),
            template: placed.template.clone(),
            budgets: Budgets {
                wake: timing.wake.unwrap_or(defaults.wake),
                lost_runner: timing.lost_runner.unwrap_or(defaults.lost_runner),
                give_up: defaults.give_up,
            },
            clock: wall_clock(),
            audit: Arc::new(MeteredAudit::new(
                TellingAudit::new(Arc::new(audit.clone())),
                meter.clone(),
                provider.capabilities().kind,
                wall_clock(),
            )),
        }));
        controller
            .acquire()
            .map_err(|error| failed("acquire")(format!("{error:?}")))?;
        let admission = Arc::new(
            RunnerAdmission::new(
                controller.clone(),
                Arc::new(SecretWorkloadIssuer::new(secrets)),
                AdoptionConfig {
                    proxy: placed
                        .model_egress
                        .clone()
                        .unwrap_or_else(|| NO_MODEL_EGRESS.to_owned()),
                    idle_report_ms: 30_000,
                },
            )
            .metered(meter, provider.capabilities().kind),
        );
        let run_defaults = RunTiming::default();
        let runs = SandboxRuns::new(
            controller.clone(),
            Arc::new(audit),
            revocations,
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
            Arc::new(TeamTurnTokens::new(
                conversations.clone(),
                Arc::new(TokenMint::new(deployment_secrets.turn_tokens())),
                DEFAULT_LEASE_TTL,
            )),
            git,
            runs.clone(),
            HubTiming::default(),
        ));
        runs.attach(&hub);
        if let Some(hosted) = &placed.hosted {
            hosted.attach(hub.clone());
        }
        Ok(Some(Arc::new(Self {
            controller,
            hub,
            runs,
            conversations,
            sweep_every: timing.sweep.unwrap_or(SWEEP_EVERY),
            mcp_stand_in: placed.mcp_stand_in.clone(),
        })))
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn serve_mcp(&self, relay: Arc<Relay>) {
        self.runs
            .serve_mcp(Arc::new(RelayedMcp(relay)), self.mcp_stand_in.clone());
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
        assert!(
            self.conversations.0.set(service.clone()).is_ok(),
            "conversations wired once"
        );
    }

    pub(crate) fn router(&self, served: ServedOrigin) -> axum::Router {
        router(self.hub.clone(), served)
    }

    pub(crate) fn run(&self, scheduler: &Arc<dyn Scheduler>) {
        scheduler.keep(
            "sandbox_runs",
            each_run(self.runs.clone(), |runs| async move {
                runs.maintain().await;
            }),
        );
        let sweep_every = self.sweep_every;
        let sweeps = (self.controller.clone(), self.hub.clone());
        scheduler.keep(
            "sandbox_sweep",
            each_run(sweeps, move |(controller, hub)| async move {
                let mut checks = SweepChecks::default();
                loop {
                    let round = Run::of_work("sandbox_sweep");
                    let swept = round.carry(controller.sweep(hub.as_ref())).await;
                    for fact in checks.after(&swept) {
                        round.raise(fact);
                    }
                    if let Err(error) = swept {
                        tracing::warn!(?error, "the sandbox sweep did not finish");
                    }
                    nessa_timer::clock::sleep(sweep_every).await;
                }
            }),
        );
        if let Some(service) = self.conversations.0.get().cloned() {
            scheduler.keep(
                "sandbox_changes",
                each_run(service, |service| async move {
                    service.run_sandbox_changes().await;
                }),
            );
        }
    }
}

struct Placed {
    provider: Arc<dyn SandboxProvider>,
    uploads: Arc<dyn SnapshotUploads>,
    template: SpecTemplate,
    timing: SandboxTimingConfig,
    mcp_stand_in: PathBuf,
    hosted: Option<super::hosted::Hosted>,
    model_egress: Option<String>,
}

impl Placed {
    fn choose(
        config: &Environment,
        chosen: &SandboxProviderConfig,
        secrets: Arc<dyn SandboxSecrets>,
    ) -> Result<Self, RunError> {
        match chosen {
            SandboxProviderConfig::LocalProcess {
                runner,
                mcp_stand_in,
                runner_address,
                model_egress,
                timing,
            } => {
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
                Ok(Self {
                    provider: Arc::new(local_provider(
                        &namespace.join("sandboxes"),
                        runner,
                        secrets,
                    )?),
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
                    timing: *timing,
                    mcp_stand_in: mcp_stand_in.clone(),
                    hosted: None,
                    model_egress: model_egress.clone(),
                })
            }
            SandboxProviderConfig::Hosted(settings) => {
                let hosted = super::hosted::compose(config, settings, secrets)?;
                Ok(Self {
                    provider: hosted.provider.clone(),
                    uploads: hosted.uploads.clone(),
                    template: hosted.template.clone(),
                    timing: settings.timing,
                    mcp_stand_in: settings.mcp_stand_in.clone(),
                    hosted: Some(hosted),
                    model_egress: None,
                })
            }
        }
    }
}

pub(crate) fn provider(
    config: &Environment,
    deployment_secrets: Option<&DeploymentSecrets>,
) -> Result<Option<Arc<dyn SandboxProvider>>, RunError> {
    let Some(chosen) = config.sandbox_provider() else {
        return Ok(None);
    };
    let secrets = deployment_secrets
        .ok_or_else(|| failed("secrets")("the secrets store is not open".to_owned()))?
        .sandbox_secrets();
    Ok(Some(Placed::choose(config, chosen, secrets)?.provider))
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

struct RelayedMcp(Arc<Relay>);

impl SandboxMcp for RelayedMcp {
    fn serve(&self, channel: McpChannel, stream: McpStream) -> McpServing {
        let relay = self.0.clone();
        Box::pin(async move {
            let origin = StandInOrigin {
                conversation: channel.conversation,
                server: channel.server,
            };
            relay.serve_from(stream, Some(&origin)).await;
        })
    }
}

fn cell_id_from_env(configured: Option<String>) -> Result<CellId, RunError> {
    let raw = configured
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(LOCAL);
    CellId::new(raw).map_err(|error| failed("cell")(error.to_string()))
}

fn sandbox_audit_path(
    config: &Environment,
    leader: &Leader,
    store_place: &Path,
) -> Result<PathBuf, RunError> {
    if leader.is_local() {
        if let Some(dir) = store_place.parent().filter(|p| !p.as_os_str().is_empty()) {
            return Ok(dir.join(SANDBOX_AUDIT_FILE));
        }
    }
    if let Some(dir) = config
        .auth_directory
        .as_deref()
        .or_else(|| config.namespace())
    {
        return Ok(dir.join(SANDBOX_AUDIT_FILE));
    }
    Err(failed("audit")(
        "no durable directory is available for sandbox-audit.jsonl".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_id_from_env_uses_configured_value_and_falls_back_to_local_when_unset() {
        assert_eq!(cell_id_from_env(None).unwrap().as_str(), LOCAL);
        assert_eq!(
            cell_id_from_env(Some("   ".to_owned())).unwrap().as_str(),
            LOCAL
        );
        assert_eq!(
            cell_id_from_env(Some("cell-us-east-1".to_owned()))
                .unwrap()
                .as_str(),
            "cell-us-east-1"
        );
        assert!(cell_id_from_env(Some("invalid cell id!".to_owned())).is_err());
    }
}
