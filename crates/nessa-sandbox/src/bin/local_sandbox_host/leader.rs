use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_deployment_core::{CellId, DeploymentId, Epoch, StoreIncarnation};
use nessa_protocol::sandbox_runner::{self, Hello, Secret};
use nessa_sandbox::{
    application::{
        AdoptionConfig, Budgets, Closing, ControllerError, ControllerParts, ControllerTerm,
        EgressAllowSet, EgressCandidate, EgressError, EgressHostPolicy, EgressVerdict, Initiator,
        NativeSnapshots, Presence, PresignedUpload, ProfileGitHosts, RunHold, RunnerAdmission,
        RunnerLink, RunnerSnapshot, RunnerTokens, SandboxController, SandboxProvider, SandboxState,
        SandboxStore, SpecTemplate, Woken, BOOTSTRAP_TOKEN,
    },
    infrastructure::{
        write_test_root, MemoryRunnerTokenSigner, MemorySandboxAudit, MemorySandboxSecrets,
        MemorySandboxStore, SecretWorkloadIssuer,
    },
    EgressRule, HostName, InstanceKey, InstanceNonce, SandboxId,
};
use serde_json::{json, Value};

use super::{clouds::FakeCloud, image, text, SIZE};

struct OpenPolicy;

#[async_trait]
impl EgressHostPolicy for OpenPolicy {
    async fn decide(
        &self,
        _conversation: &str,
        _candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        Ok(EgressVerdict::Allowed {
            policies: vec!["open".to_owned()],
        })
    }
}

struct NoGitHosts;

#[async_trait]
impl ProfileGitHosts for NoGitHosts {
    async fn github_hosts(&self, _conversation: &str) -> Result<Vec<HostName>, EgressError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct Link {
    connected: Mutex<BTreeSet<String>>,
    absent_ms: AtomicU64,
    held: Mutex<BTreeSet<String>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[async_trait]
impl RunnerLink for Link {
    fn presence(&self, key: &InstanceKey) -> Presence {
        if locked(&self.connected).contains(&key.name()) {
            Presence::Connected
        } else {
            Presence::AbsentFor(Duration::from_millis(self.absent_ms.load(Ordering::SeqCst)))
        }
    }

    fn close(&self, key: &InstanceKey, _why: Closing) {
        locked(&self.connected).remove(&key.name());
    }

    fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
        locked(&self.held)
            .insert(key.sandbox.to_string())
            .then_some(RunHold(1))
    }

    fn release_runs(&self, key: &InstanceKey, _hold: RunHold) {
        locked(&self.held).remove(&key.sandbox.to_string());
    }

    async fn snapshot(
        &self,
        _key: &InstanceKey,
        _hold: RunHold,
        _upload: Option<PresignedUpload>,
    ) -> Result<RunnerSnapshot, ControllerError> {
        Ok(RunnerSnapshot {
            bytes: 0,
            sha256: [0; 32],
        })
    }
}

pub struct Leader {
    controller: Arc<SandboxController>,
    admission: RunnerAdmission,
    store: MemorySandboxStore,
    audit: MemorySandboxAudit,
    link: Link,
    clock: Arc<AtomicU64>,
    cloud: Arc<dyn FakeCloud>,
}

pub fn secrets() -> Arc<MemorySandboxSecrets> {
    Arc::new(MemorySandboxSecrets::new())
}

fn failed(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

fn person() -> Initiator {
    Initiator::Person("user:stress".to_owned())
}

impl Leader {
    pub fn over(
        provider: Arc<dyn SandboxProvider>,
        secrets: Arc<MemorySandboxSecrets>,
        cloud: Arc<dyn FakeCloud>,
        request: &Value,
    ) -> Result<Self, String> {
        write_test_root(secrets.as_ref()).map_err(failed)?;
        let deployment = DeploymentId::new(text(request, "deployment")?).map_err(failed)?;
        let cell = CellId::new("local").map_err(failed)?;
        let store = MemorySandboxStore::new();
        let audit = MemorySandboxAudit::new();
        let clock = Arc::new(AtomicU64::new(1_000_000));
        let signer = Arc::new(MemoryRunnerTokenSigner::generate().map_err(failed)?);
        let now = clock.clone();
        let controller = Arc::new(SandboxController::new(ControllerParts {
            term: ControllerTerm {
                epoch: Epoch::new(1).map_err(failed)?,
                store: StoreIncarnation::parse(text(request, "store")?).map_err(failed)?,
                deployment: deployment.clone(),
                cell: cell.clone(),
            },
            store: Arc::new(store.same_database()),
            provider,
            secrets: secrets.clone(),
            tokens: RunnerTokens::new(signer, deployment, cell),
            egress: EgressAllowSet::new(
                Arc::new(NoGitHosts),
                Arc::new(OpenPolicy),
                Arc::new(audit.clone()),
            ),
            uploads: Arc::new(NativeSnapshots),
            template: SpecTemplate {
                image: image(),
                size: SIZE,
                runner_url: "wss://leader.example/v1/sandbox-runner".to_owned(),
                outside: vec![EgressRule::Allow {
                    host: HostName::new("leader.example").map_err(failed)?,
                    port: 443,
                }],
            },
            budgets: Budgets::default(),
            clock: Arc::new(move || now.load(Ordering::SeqCst)),
            audit: Arc::new(audit.clone()),
        }));
        controller.acquire().map_err(failed)?;
        let admission = RunnerAdmission::new(
            controller.clone(),
            Arc::new(SecretWorkloadIssuer::new(secrets)),
            AdoptionConfig {
                proxy: "https://egress.example".to_owned(),
                idle_report_ms: 30_000,
            },
        );
        Ok(Self {
            controller,
            admission,
            store,
            audit,
            link: Link::default(),
            clock,
            cloud,
        })
    }

    fn serving(&self, conversation: &str) -> Result<InstanceKey, String> {
        let sandbox = SandboxId::for_conversation(conversation).map_err(failed)?;
        self.store
            .load(&sandbox)
            .map_err(failed)?
            .map(|stored| stored.record.instance_key())
            .ok_or_else(|| "the chat has no sandbox".to_owned())
    }

    pub async fn answer(&self, request: &Value) -> Option<Result<Value, String>> {
        let op = request["op"].as_str()?;
        let chat = || text(request, "conversation");
        Some(match op {
            "leaderWake" => match chat() {
                Ok(chat) => self.controller.wake(chat, person()).await.map_err(failed).map(
                    |woken| match woken {
                        Woken::Asked(key) | Woken::AlreadyLive(key) => {
                            json!({ "name": key.name(), "generation": key.generation.get() })
                        }
                    },
                ),
                Err(missing) => Err(missing),
            },
            "leaderHello" => self.hello(request).await,
            "leaderSleep" => match chat() {
                Ok(chat) => self
                    .controller
                    .sleep(chat, person(), &self.link)
                    .await
                    .map(|snapshot| json!(snapshot.id))
                    .map_err(failed),
                Err(missing) => Err(missing),
            },
            "leaderLosesRunner" => chat().and_then(|chat| {
                let key = self.serving(chat)?;
                locked(&self.link.connected).remove(&key.name());
                self.cloud.lose_runner(&key);
                Ok(json!("lost"))
            }),
            "leaderWaits" => {
                let millis = request["millis"].as_u64().unwrap_or(0);
                self.clock.fetch_add(millis, Ordering::SeqCst);
                self.link.absent_ms.fetch_add(millis, Ordering::SeqCst);
                Ok(json!("waited"))
            }
            "leaderSweep" => self
                .controller
                .sweep(&self.link)
                .await
                .map(|swept| {
                    json!({
                        "abandoned": swept.abandoned.iter().map(ToString::to_string).collect::<Vec<_>>(),
                        "settled": swept.settled.iter().map(ToString::to_string).collect::<Vec<_>>(),
                        "destroyed": swept.destroyed.iter().map(InstanceKey::name).collect::<Vec<_>>(),
                        "failed": swept.failed.iter().map(|(sandbox, error)| format!("{sandbox}: {error:?}")).collect::<Vec<_>>(),
                    })
                })
                .map_err(failed),
            "leaderRecord" => chat().and_then(|chat| {
                let sandbox = SandboxId::for_conversation(chat).map_err(failed)?;
                let record = self
                    .store
                    .load(&sandbox)
                    .map_err(failed)?
                    .ok_or("the chat has no sandbox")?
                    .record;
                Ok(json!({
                    "state": match record.state {
                        SandboxState::Asleep => "asleep",
                        SandboxState::Waking { .. } => "waking",
                        SandboxState::Awake { .. } => "awake",
                        SandboxState::Stopping { .. } => "stopping",
                        SandboxState::Destroying => "destroying",
                    },
                    "generation": record.generation.get(),
                    "snapshot": record.snapshot.map(|snapshot| snapshot.id),
                }))
            }),
            "leaderActions" => Ok(Value::Array(
                self.audit
                    .events()
                    .iter()
                    .filter(|event| event.effect.is_none())
                    .map(|event| json!(format!("{:?}", event.action)))
                    .collect(),
            )),
            _ => return None,
        })
    }

    async fn hello(&self, request: &Value) -> Result<Value, String> {
        let key = self.serving(text(request, "conversation")?)?;
        let environment = self
            .cloud
            .environment(&key)
            .ok_or("the key has no running instance")?;
        let hello = Hello {
            protocol: sandbox_runner::fingerprint(),
            build: "stress".to_owned(),
            sandbox: key.sandbox.as_str().to_owned(),
            store_incarnation: key.store.to_string(),
            generation: key.generation.get(),
            instance: InstanceNonce([7; 16]).to_string(),
            credential: Secret(
                environment
                    .get(BOOTSTRAP_TOKEN)
                    .cloned()
                    .ok_or("the runner has no bootstrap token")?,
            ),
            adopted: None,
            runs: Vec::new(),
            timings: nessa_protocol::sandbox_runner::HelloTimings::default(),
        };
        self.admission.admit(&hello).await.map_err(failed)?;
        locked(&self.link.connected).insert(key.name());
        self.link.absent_ms.store(0, Ordering::SeqCst);
        Ok(json!({ "name": key.name() }))
    }
}
