use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_deployment_core::{CellId, DeploymentId, Epoch, StoreIncarnation};
use nessa_protocol::sandbox_runner::{self, Hello, RefusedReason, Secret};
use nessa_sandbox::application::{
    EffectKind, EffectOutcome, RunHold, SandboxEffect, SandboxError, UploadEnd, UploadEndedEvent,
};
use nessa_sandbox::{
    application::{
        AdoptionConfig, Budgets, Closing, ControllerError, ControllerParts, ControllerTerm,
        EgressAllowSet, EgressCandidate, EgressError, EgressHostPolicy, EgressVerdict, Initiator,
        InstanceState, MeteredAudit, MeteredProvider, NativeSnapshots, Presence, PresignedUpload,
        ProfileGitHosts, Refusal, RunnerAdmission, RunnerLink, RunnerSnapshot, RunnerTokens,
        SandboxAction, SandboxAudit, SandboxAuditError, SandboxAuditEvent, SandboxController,
        SandboxMeasure, SandboxMeter, SandboxProvider, SandboxSecrets, SandboxState, SandboxStore,
        SnapshotUploads, SpecTemplate, SweepChecks, Swept, TellingAudit, WakePhase, Woken,
        BOOTSTRAP_TOKEN,
    },
    infrastructure::{
        write_test_root, MemoryProvider, MemoryRunnerTokenSigner, MemorySandboxAudit,
        MemorySandboxSecrets, MemorySandboxStore, SecretWorkloadIssuer,
    },
    EgressRule, HostName, ImageRef, InstanceKey, InstanceNonce, SandboxId, SandboxSize,
};
use nessa_telemetry::testing::{told_lines_in, Told};

const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

fn person() -> Initiator {
    Initiator::Person("user:ana".to_owned())
}

struct OpenPolicy;

#[async_trait]
impl EgressHostPolicy for OpenPolicy {
    async fn decide(
        &self,
        _conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        Ok(if candidate.host.as_str() == "static.crates.io" {
            EgressVerdict::NotPermitted
        } else {
            EgressVerdict::Allowed {
                policies: vec!["open".to_owned()],
            }
        })
    }
}

struct GitHub;

#[async_trait]
impl ProfileGitHosts for GitHub {
    async fn github_hosts(&self, _conversation: &str) -> Result<Vec<HostName>, EgressError> {
        Ok(vec![HostName::new("github.com").unwrap()])
    }
}

#[derive(Default)]
struct Link {
    connected: Mutex<BTreeMap<String, ()>>,
    closed: Mutex<Vec<(String, Closing)>>,
    absent: Mutex<Duration>,
    taken: Mutex<Option<RunnerSnapshot>>,
    held: Mutex<Vec<String>>,
}

impl Link {
    fn connect(&self, key: &InstanceKey) {
        self.connected.lock().unwrap().insert(key.name(), ());
    }
}

#[async_trait]
impl RunnerLink for Link {
    fn presence(&self, key: &InstanceKey) -> Presence {
        if self.connected.lock().unwrap().contains_key(&key.name()) {
            Presence::Connected
        } else {
            Presence::AbsentFor(*self.absent.lock().unwrap())
        }
    }

    fn close(&self, key: &InstanceKey, why: Closing) {
        self.connected.lock().unwrap().remove(&key.name());
        self.closed.lock().unwrap().push((key.name(), why));
    }

    fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
        let mut held = self.held.lock().unwrap();
        if held.contains(&key.sandbox.to_string()) {
            return None;
        }
        held.push(key.sandbox.to_string());
        Some(RunHold(1))
    }

    fn release_runs(&self, key: &InstanceKey, _hold: RunHold) {
        self.held
            .lock()
            .unwrap()
            .retain(|held| *held != key.sandbox.to_string());
    }

    async fn snapshot(
        &self,
        _key: &InstanceKey,
        _hold: RunHold,
        _upload: Option<nessa_sandbox::application::PresignedUpload>,
    ) -> Result<RunnerSnapshot, ControllerError> {
        Ok(self
            .taken
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(RunnerSnapshot {
                bytes: 0,
                sha256: [0; 32],
            }))
    }
}

struct World {
    store: MemorySandboxStore,
    provider: Arc<MemoryProvider>,
    secrets: Arc<MemorySandboxSecrets>,
    signer: Arc<MemoryRunnerTokenSigner>,
    clock: Arc<AtomicU64>,
    root: String,
    audit: MemorySandboxAudit,
    uploads: Arc<dyn SnapshotUploads>,
    meter: Option<Arc<Measured>>,
}

#[derive(Default)]
struct SignedUploads {
    discarded: Mutex<Vec<String>>,
    unnamed: Vec<String>,
    refusing: bool,
}

#[async_trait]
impl SnapshotUploads for SignedUploads {
    async fn presign(&self, key: &InstanceKey) -> Result<Option<PresignedUpload>, ControllerError> {
        Ok(Some(PresignedUpload {
            id: format!("{}-upload", key.name()),
            url: "https://bucket.example/upload".to_owned(),
            expires_at_ms: u64::MAX,
            max_bytes: 1 << 20,
        }))
    }

    async fn discard(&self, upload: &str) -> Result<(), SandboxError> {
        if self.refusing {
            return Err(SandboxError::Unavailable("the bucket is away".to_owned()));
        }
        self.discarded.lock().unwrap().push(upload.to_owned());
        Ok(())
    }

    async fn unnamed(
        &self,
        named: &BTreeSet<String>,
        _now_ms: u64,
    ) -> Result<Vec<String>, SandboxError> {
        Ok(self
            .unnamed
            .iter()
            .filter(|upload| !named.contains(*upload))
            .cloned()
            .collect())
    }
}

#[derive(Default)]
struct Measured(Mutex<Vec<SandboxMeasure>>);

impl Measured {
    fn take(&self) -> Vec<SandboxMeasure> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

impl SandboxMeter for Measured {
    fn measure(&self, measure: SandboxMeasure) {
        self.0.lock().unwrap().push(measure);
    }
}

fn incarnation(byte: u8) -> StoreIncarnation {
    StoreIncarnation::from_bytes([byte; 16])
}

impl World {
    fn new() -> Self {
        let secrets = Arc::new(MemorySandboxSecrets::new());
        let root = write_test_root(secrets.as_ref()).unwrap();
        Self {
            store: MemorySandboxStore::new(),
            provider: Arc::new(MemoryProvider::with_secrets(1 << 20, secrets.clone())),
            secrets,
            signer: Arc::new(MemoryRunnerTokenSigner::generate().unwrap()),
            clock: Arc::new(AtomicU64::new(1_000_000)),
            root,
            audit: MemorySandboxAudit::new(),
            uploads: Arc::new(NativeSnapshots),
            meter: None,
        }
    }

    fn metered() -> (Self, Arc<Measured>) {
        let measured = Arc::new(Measured::default());
        let world = Self {
            meter: Some(measured.clone()),
            ..Self::new()
        };
        (world, measured)
    }

    fn controller(&self, epoch: u64, store: StoreIncarnation) -> Arc<SandboxController> {
        let deployment = DeploymentId::new("acme").unwrap();
        let cell = CellId::new("cell-1").unwrap();
        let clock = self.clock.clone();
        let clock: nessa_sandbox::application::Clock =
            Arc::new(move || clock.load(Ordering::SeqCst));
        let (provider, audit): (Arc<dyn SandboxProvider>, Arc<dyn SandboxAudit>) = match &self.meter
        {
            Some(meter) => (
                Arc::new(MeteredProvider::new(
                    self.provider.clone(),
                    meter.clone(),
                    clock.clone(),
                )),
                Arc::new(MeteredAudit::new(
                    self.audit.clone(),
                    meter.clone(),
                    self.provider.capabilities().kind,
                    clock.clone(),
                )),
            ),
            None => (self.provider.clone(), Arc::new(self.audit.clone())),
        };
        let audit = Arc::new(TellingAudit::new(audit));
        let controller = SandboxController::new(ControllerParts {
            term: ControllerTerm {
                epoch: Epoch::new(epoch).unwrap(),
                store,
                deployment: deployment.clone(),
                cell: cell.clone(),
            },
            store: Arc::new(self.store.same_database()),
            provider,
            secrets: self.secrets.clone(),
            tokens: RunnerTokens::new(self.signer.clone(), deployment, cell),
            egress: EgressAllowSet::new(
                Arc::new(GitHub),
                Arc::new(OpenPolicy),
                Arc::new(self.audit.clone()),
            ),
            uploads: self.uploads.clone(),
            template: SpecTemplate {
                image: ImageRef {
                    repository: "ghcr.io/nessalabs/sandbox".to_owned(),
                    digest: [0xab; 32],
                },
                size: SandboxSize {
                    vcpu_milli: 2000,
                    memory_mib: 4096,
                    disk_gib: 20,
                },
                runner_url: "wss://acme.example/v1/sandbox-runner".to_owned(),
                outside: vec![EgressRule::Allow {
                    host: HostName::new("egress.acme.example").unwrap(),
                    port: 443,
                }],
            },
            budgets: Budgets::default(),
            clock,
            audit,
        });
        controller.acquire().unwrap();
        Arc::new(controller)
    }

    fn admission(&self, controller: &Arc<SandboxController>) -> RunnerAdmission {
        let admission = RunnerAdmission::new(
            controller.clone(),
            Arc::new(SecretWorkloadIssuer::new(self.secrets.clone())),
            AdoptionConfig {
                proxy: "https://egress.acme.example".to_owned(),
                idle_report_ms: 30_000,
            },
        );
        match &self.meter {
            Some(meter) => admission.metered(meter.clone(), self.provider.capabilities().kind),
            None => admission,
        }
    }

    fn advance(&self, by: Duration) {
        self.clock
            .fetch_add(by.as_millis() as u64, Ordering::SeqCst);
    }

    fn record(&self) -> nessa_sandbox::application::SandboxRecord {
        self.store
            .load(&SandboxId::for_conversation(CHAT).unwrap())
            .unwrap()
            .unwrap()
            .record
    }

    async fn boot(&self, key: &InstanceKey) {
        for _ in 0..4 {
            if self.provider.state(key).await.unwrap() == InstanceState::Running {
                return;
            }
        }
        panic!("{key} never came up");
    }

    fn hello(&self, key: &InstanceKey, nonce: u8) -> Hello {
        let environment = self.provider.runner_environment(key).unwrap();
        Hello {
            protocol: sandbox_runner::fingerprint(),
            build: "test".to_owned(),
            sandbox: key.sandbox.as_str().to_owned(),
            store_incarnation: key.store.to_string(),
            generation: key.generation.get(),
            instance: InstanceNonce([nonce; 16]).to_string(),
            credential: Secret(environment[BOOTSTRAP_TOKEN].clone()),
            adopted: None,
            runs: Vec::new(),
            timings: nessa_protocol::sandbox_runner::HelloTimings::default(),
        }
    }
}

fn asked(woken: Woken) -> InstanceKey {
    match woken {
        Woken::Asked(key) => key,
        other => panic!("expected a new generation, got {other:?}"),
    }
}

#[tokio::test]
async fn a_wake_is_admitted_once_and_adopts_with_a_certificate_and_the_allow_set() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let key = asked(controller.wake(CHAT, person()).await.unwrap());
    assert_eq!(key.generation.get(), 1);
    assert!(matches!(
        controller.wake(CHAT, person()).await.unwrap(),
        Woken::AlreadyLive(_)
    ));
    world.boot(&key).await;

    let adoption = admission.admit(&world.hello(&key, 7)).await.unwrap();
    assert_eq!(adoption.adopt.epoch, 1);
    assert_eq!(adoption.adopt.store_incarnation, incarnation(1).to_string());
    assert_eq!(
        adoption.adopt.workload_certificate.subject,
        key.workload_name(&DeploymentId::new("acme").unwrap())
    );
    assert!(adoption
        .adopt
        .workload_certificate
        .chain_pem
        .ends_with(&world.root));
    let hosts: Vec<&str> = adoption
        .adopt
        .egress_policy
        .hosts
        .iter()
        .map(|host| host.host.as_str())
        .collect();
    assert!(hosts.contains(&"registry.npmjs.org"));
    assert!(hosts.contains(&"github.com"));
    assert!(!hosts.contains(&"static.crates.io"), "the policy decides");
    assert_eq!(adoption.adopt.egress_policy.git_hosts, vec!["github.com"]);
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));
    assert!(
        world
            .secrets
            .read(&nessa_sandbox::application::bootstrap_token(&key.name()))
            .unwrap()
            .is_none(),
        "the bootstrap secret is forgotten once its runner is admitted"
    );

    let again = admission.admit(&world.hello(&key, 7)).await;
    assert!(again.is_ok(), "the same instance may dial again");
    let other = admission.admit(&world.hello(&key, 8)).await;
    assert_eq!(other.unwrap_err().0, RefusedReason::Superseded);

    let mut session = world.hello(&key, 7);
    session.credential = adoption.adopt.session.clone();
    assert!(admission.admit(&session).await.is_ok());
    session.instance = InstanceNonce([9; 16]).to_string();
    assert_eq!(
        admission.admit(&session).await.unwrap_err().0,
        RefusedReason::BadCredential,
        "a session token names its instance"
    );
}

#[tokio::test]
async fn a_forged_or_expired_credential_is_refused() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let key = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&key).await;
    let hello = world.hello(&key, 1);

    let mut forged = hello.clone();
    let token = forged.credential.0.clone();
    let (body, _) = token.rsplit_once('.').unwrap();
    forged.credential = Secret(format!("{body}.AAAA"));
    assert_eq!(
        admission.admit(&forged).await.unwrap_err().0,
        RefusedReason::BadCredential
    );

    let mut lying = hello.clone();
    lying.generation = 2;
    assert_eq!(
        admission.admit(&lying).await.unwrap_err().0,
        RefusedReason::BadCredential
    );

    let mut old = hello.clone();
    old.protocol = "something else".to_owned();
    assert_eq!(
        admission.admit(&old).await.unwrap_err().0,
        RefusedReason::ProtocolMismatch
    );

    world.advance(Duration::from_secs(181));
    assert_eq!(
        admission.admit(&hello).await.unwrap_err().0,
        RefusedReason::BadCredential,
        "a bootstrap token lives only for the wake budget"
    );
}

#[tokio::test]
async fn sleep_commits_the_snapshot_and_the_next_wake_restores_it() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    link.connect(&first);
    world
        .provider
        .write_workspace(&first, "src/main.rs", b"fn main() {}")
        .unwrap();
    let digest = world.provider.workspace_digest(&first).unwrap();

    let snapshot = controller.sleep(CHAT, person(), &link).await.unwrap();
    assert!(matches!(
        world.record().state,
        SandboxState::Stopping { .. }
    ));
    assert_eq!(world.record().snapshot, Some(snapshot));
    assert_eq!(
        link.closed.lock().unwrap().last().map(|closed| closed.1),
        Some(Closing::Sleeping)
    );
    assert!(matches!(
        controller.wake(CHAT, person()).await,
        Err(ControllerError::Refused(Refusal::Wake(_)))
    ));

    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);

    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    assert_eq!(second.generation.get(), 2);
    world.boot(&second).await;
    assert_eq!(world.provider.workspace_digest(&second).unwrap(), digest);
}

#[tokio::test]
async fn spec_hcmp_003_an_upload_that_became_no_snapshot_is_abandoned() {
    let uploads = Arc::new(SignedUploads::default());
    let world = World {
        uploads: uploads.clone(),
        ..World::new()
    };
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();

    struct SilentRunner(Link);
    #[async_trait]
    impl RunnerLink for SilentRunner {
        fn presence(&self, key: &InstanceKey) -> Presence {
            self.0.presence(key)
        }
        fn close(&self, key: &InstanceKey, why: Closing) {
            self.0.close(key, why);
        }
        fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
            self.0.hold_runs(key)
        }
        fn release_runs(&self, key: &InstanceKey, hold: RunHold) {
            self.0.release_runs(key, hold);
        }
        async fn snapshot(
            &self,
            _key: &InstanceKey,
            _hold: RunHold,
            _upload: Option<PresignedUpload>,
        ) -> Result<RunnerSnapshot, ControllerError> {
            Err(ControllerError::Runner("no answer".to_owned()))
        }
    }
    let link = SilentRunner(Link::default());
    link.0.connect(&first);
    assert!(matches!(
        controller.sleep(CHAT, person(), &link).await,
        Err(ControllerError::Runner(_))
    ));
    let upload = format!("{}-upload", first.name());
    assert_eq!(*uploads.discarded.lock().unwrap(), vec![upload.clone()]);
    assert_eq!(
        world.audit.uploads_ended(),
        vec![UploadEndedEvent {
            upload,
            end: UploadEnd::Abandoned {
                instance: first.clone(),
                why: ControllerError::Runner("no answer".to_owned()).to_string(),
            },
            initiator: person(),
            epoch: Epoch::new(1).unwrap(),
            outcome: EffectOutcome::Asked,
        }]
    );

    world.audit.fail(true);
    assert!(controller.sleep(CHAT, person(), &link).await.is_err());
    assert_eq!(uploads.discarded.lock().unwrap().len(), 2);
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));
}

#[tokio::test]
async fn spec_hcmp_004_the_sweep_ends_each_upload_no_record_names_and_audits_it() {
    let left = |refusing| {
        Arc::new(SignedUploads {
            unnamed: vec!["left-behind".to_owned()],
            refusing,
            ..SignedUploads::default()
        })
    };
    let ended = |outcome| UploadEndedEvent {
        upload: "left-behind".to_owned(),
        end: UploadEnd::Unnamed,
        initiator: Initiator::Leader,
        epoch: Epoch::new(1).unwrap(),
        outcome,
    };

    let uploads = left(false);
    let world = World {
        uploads: uploads.clone(),
        ..World::new()
    };
    let controller = world.controller(1, incarnation(1));
    let swept = controller.sweep(&Link::default()).await.unwrap();
    assert_eq!(swept.uploads_ended, ["left-behind"]);
    assert_eq!(*uploads.discarded.lock().unwrap(), ["left-behind"]);
    assert_eq!(world.audit.uploads_ended(), [ended(EffectOutcome::Asked)]);

    world.audit.fail(true);
    assert!(matches!(
        controller.sweep(&Link::default()).await,
        Err(ControllerError::Audit { .. })
    ));
    assert_eq!(
        uploads.discarded.lock().unwrap().len(),
        2,
        "the object is deleted though its record could not be written"
    );

    let world = World {
        uploads: left(true),
        ..World::new()
    };
    let controller = world.controller(1, incarnation(1));
    let swept = controller.sweep(&Link::default()).await.unwrap();
    assert!(swept.uploads_ended.is_empty());
    assert!(matches!(
        world.audit.uploads_ended().as_slice(),
        [UploadEndedEvent {
            outcome: EffectOutcome::Failed(_),
            ..
        }]
    ));
}

#[tokio::test]
async fn a_snapshot_answer_after_a_reset_is_dropped() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&first, "secret.txt", b"before the reset")
        .unwrap();

    struct ResettingLink<'a> {
        inner: Link,
        controller: &'a SandboxController,
    }
    #[async_trait]
    impl RunnerLink for ResettingLink<'_> {
        fn presence(&self, key: &InstanceKey) -> Presence {
            self.inner.presence(key)
        }
        fn close(&self, key: &InstanceKey, why: Closing) {
            self.inner.close(key, why);
        }
        fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
            self.inner.hold_runs(key)
        }
        fn release_runs(&self, key: &InstanceKey, hold: RunHold) {
            self.inner.release_runs(key, hold);
        }
        async fn snapshot(
            &self,
            key: &InstanceKey,
            hold: RunHold,
            upload: Option<nessa_sandbox::application::PresignedUpload>,
        ) -> Result<RunnerSnapshot, ControllerError> {
            self.controller
                .reset(CHAT, person(), &Link::default())
                .await
                .unwrap();
            self.inner.snapshot(key, hold, upload).await
        }
    }
    let link = ResettingLink {
        inner: Link::default(),
        controller: &controller,
    };
    link.inner.connect(&first);
    assert!(matches!(
        controller.sleep(CHAT, person(), &link).await.unwrap_err(),
        ControllerError::Raced | ControllerError::Provider(_)
    ));
    let record = world.record();
    assert_eq!(record.state, SandboxState::Asleep);
    assert_eq!(record.snapshot, None, "the reset's empty disk stands");

    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    assert_eq!(
        world.provider.workspace_digest(&second).unwrap(),
        {
            let empty = World::new();
            let fresh = empty.controller(1, incarnation(1));
            let key = asked(fresh.wake(CHAT, person()).await.unwrap());
            empty.provider.workspace_digest(&key).unwrap()
        },
        "the next generation starts on an empty disk"
    );
}

#[tokio::test]
async fn a_reset_closes_the_runner_and_refuses_its_late_hello() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    let hello = world.hello(&first, 1);
    admission.admit(&hello).await.unwrap();
    link.connect(&first);

    controller.reset(CHAT, person(), &link).await.unwrap();
    assert!(!link.connected(&first));
    assert_eq!(
        world.provider.state(&first).await.unwrap(),
        InstanceState::Gone
    );
    assert_eq!(
        admission.admit(&hello).await.unwrap_err().0,
        RefusedReason::Superseded
    );
    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    assert_eq!(second.generation.get(), 2);
}

#[tokio::test]
async fn a_destroyed_sandbox_keeps_its_record_and_never_wakes() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    let hello = world.hello(&first, 1);

    controller.destroy(CHAT, person(), &link).await.unwrap();
    assert_eq!(world.record().state, SandboxState::Destroying);
    assert!(matches!(
        controller.wake(CHAT, person()).await,
        Err(ControllerError::Refused(Refusal::Wake(
            nessa_sandbox::domain::lifecycle::WakeRefusal::Destroyed
        )))
    ));
    assert_eq!(
        admission.admit(&hello).await.unwrap_err().0,
        RefusedReason::Destroyed
    );
    assert_eq!(
        world.provider.state(&first).await.unwrap(),
        InstanceState::Gone
    );
    controller.destroy(CHAT, person(), &link).await.unwrap();
}

#[tokio::test]
async fn a_lost_wake_times_out_and_its_late_instance_is_swept() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.advance(Duration::from_secs(200));
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(swept.timed_out.len(), 1);
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert!(swept.destroyed.contains(&first), "the orphan is collected");

    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    assert_eq!(second.generation.get(), 2);
    assert!(admission.admit(&world.hello(&second, 2)).await.is_ok());
}

#[tokio::test]
async fn a_runner_gone_past_the_budget_puts_the_sandbox_to_sleep() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();

    *link.absent.lock().unwrap() = Duration::from_secs(10);
    controller.sweep(&link).await.unwrap();
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));

    world.provider.stop(&first).await.unwrap();
    *link.absent.lock().unwrap() = Duration::from_secs(120);
    world.advance(Duration::from_secs(120));
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
}

#[tokio::test]
async fn a_runner_lost_on_a_running_instance_sleeps_with_its_disk() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&first, "src/lib.rs", b"work after the last snapshot")
        .unwrap();
    let digest = world.provider.workspace_digest(&first).unwrap();

    *link.absent.lock().unwrap() = Duration::from_secs(120);
    let swept = controller.sweep(&link).await.unwrap();
    assert!(
        swept.abandoned.is_empty(),
        "a runner seen within the budget is not lost"
    );
    world.advance(Duration::from_secs(120));
    let sleeping = link.hold_runs(&first).unwrap();
    let swept = controller.sweep(&link).await.unwrap();
    assert!(
        swept.abandoned.is_empty(),
        "the sweep snapshots only while it holds the sandbox's runs"
    );
    link.release_runs(&first, sleeping);
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(swept.abandoned.len(), 1);
    assert!(
        link.hold_runs(&first).is_some(),
        "the sweep released its hold"
    );
    let record = world.record();
    assert!(matches!(record.state, SandboxState::Stopping { .. }));
    assert!(record.snapshot.is_some(), "the provider snapshots the disk");
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    assert_eq!(world.provider.workspace_digest(&second).unwrap(), digest);
}

fn only_the_runner_snapshots() -> World {
    let world = World::new();
    World {
        provider: Arc::new(
            MemoryProvider::with_secrets(1 << 20, world.secrets.clone())
                .snapshotting_only_through_its_runner(),
        ),
        ..world
    }
}

#[tokio::test]
async fn a_lost_runner_only_it_could_snapshot_is_given_up_with_the_last_snapshot() {
    let world = only_the_runner_snapshots();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&first, "src/lib.rs", b"kept by the sleep")
        .unwrap();
    let kept = world.provider.workspace_digest(&first).unwrap();
    link.connect(&first);
    controller.sleep(CHAT, person(), &link).await.unwrap();
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    let snapshot = world.record().snapshot.unwrap();

    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    admission.admit(&world.hello(&second, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&second, "src/lib.rs", b"lost with the runner")
        .unwrap();

    *link.absent.lock().unwrap() = Duration::from_secs(120);
    world.advance(Duration::from_secs(120));
    let swept = controller.sweep(&link).await.unwrap();
    assert!(
        swept.abandoned.is_empty(),
        "the give-up waits its own, longer budget"
    );
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));

    *link.absent.lock().unwrap() = Duration::from_secs(400);
    world.advance(Duration::from_secs(280));
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(swept.abandoned, vec![second.sandbox.clone()]);
    let record = world.record();
    assert!(matches!(record.state, SandboxState::Stopping { .. }));
    assert_eq!(record.snapshot, Some(snapshot.clone()));
    assert!(
        actions(&world).contains(&(SandboxAction::RunnerGivenUp, Initiator::Leader)),
        "the give-up is audited as the leader's"
    );
    assert!(
        effects(&world)
            .iter()
            .all(|(action, _, _)| *action != SandboxAction::RunnerGivenUp),
        "the kept snapshot is not deleted"
    );
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert_eq!(world.record().snapshot, Some(snapshot));
    let third = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&third).await;
    assert_eq!(world.provider.workspace_digest(&third).unwrap(), kept);
}

#[tokio::test]
async fn a_failing_audit_fails_the_give_up_but_the_instance_is_still_stopped() {
    let world = only_the_runner_snapshots();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    link.connect(&first);
    controller.sleep(CHAT, person(), &link).await.unwrap();
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    let snapshot = world.record().snapshot.unwrap();
    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    admission.admit(&world.hello(&second, 1)).await.unwrap();

    *link.absent.lock().unwrap() = Duration::from_secs(400);
    world.advance(Duration::from_secs(400));
    world.audit.fail(true);
    assert!(matches!(
        controller.sweep(&link).await,
        Err(ControllerError::Audit { also: None, .. })
    ));
    let record = world.record();
    assert!(matches!(record.state, SandboxState::Stopping { .. }));
    assert_eq!(record.snapshot, Some(snapshot));
    assert_eq!(
        link.closed.lock().unwrap().last().cloned(),
        Some((second.name(), Closing::Sleeping)),
        "the lost runner's connection is closed although its audit failed"
    );
    assert_ne!(
        world.provider.state(&second).await.unwrap(),
        InstanceState::Running,
        "the given-up instance is stopped although its audit failed"
    );
}

#[tokio::test]
async fn a_runner_that_dials_again_is_not_given_up() {
    let world = only_the_runner_snapshots();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    let mut session = world.hello(&first, 1);
    session.credential = admission
        .admit(&world.hello(&first, 1))
        .await
        .unwrap()
        .adopt
        .session;
    world.advance(Duration::from_secs(400));
    *link.absent.lock().unwrap() = Duration::from_secs(400);
    admission.admit(&session).await.unwrap();
    let swept = controller.sweep(&link).await.unwrap();
    assert!(swept.abandoned.is_empty());
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));
}

#[tokio::test]
async fn a_runner_that_dials_again_keeps_its_sandbox_awake() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    let before = world.store.load(&first.sandbox).unwrap().unwrap().revision;
    world.advance(Duration::from_secs(120));
    *link.absent.lock().unwrap() = Duration::from_secs(120);
    let mut session = world.hello(&first, 1);
    session.credential = admission
        .admit(&world.hello(&first, 1))
        .await
        .unwrap()
        .adopt
        .session;
    admission.admit(&session).await.unwrap();
    assert!(
        world.store.load(&first.sandbox).unwrap().unwrap().revision > before,
        "every accepted hello writes the record"
    );
    let swept = controller.sweep(&link).await.unwrap();
    assert!(swept.abandoned.is_empty());
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));
}

#[tokio::test]
async fn destroying_a_chat_with_no_sandbox_yet_leaves_a_tombstone() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    controller.destroy(CHAT, person(), &link).await.unwrap();
    assert_eq!(world.record().state, SandboxState::Destroying);
    assert!(matches!(
        controller.wake(CHAT, person()).await,
        Err(ControllerError::Refused(Refusal::Wake(
            nessa_sandbox::domain::lifecycle::WakeRefusal::Destroyed
        )))
    ));
}

#[tokio::test]
async fn a_restored_record_wakes_under_the_new_incarnation() {
    let world = World::new();
    let old = world.controller(1, incarnation(1));
    let first = asked(old.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    let stale = world.hello(&first, 1);
    world.provider.destroy(&first).await.unwrap();

    let restored = world.controller(2, incarnation(2));
    let record = world.record();
    assert_eq!(record.store, incarnation(2), "acquire rolled it forward");
    assert_eq!(record.state, SandboxState::Asleep);
    let second = asked(restored.wake(CHAT, person()).await.unwrap());
    assert_eq!(second.store, incarnation(2));
    assert_eq!(second.generation.get(), 2);
    assert_eq!(
        world
            .admission(&restored)
            .admit(&stale)
            .await
            .unwrap_err()
            .0,
        RefusedReason::ForeignIncarnation,
        "a runner of the old incarnation is refused for good"
    );
}

#[tokio::test]
async fn a_deposed_controller_cannot_write() {
    let world = World::new();
    let old = world.controller(1, incarnation(1));
    let _new = world.controller(2, incarnation(1));
    assert_eq!(old.acquire().unwrap_err(), ControllerError::NotLeading);
    assert_eq!(
        old.wake(CHAT, person()).await.unwrap_err(),
        ControllerError::NotLeading
    );
    let link = Link::default();
    assert!(matches!(
        old.reset(CHAT, person(), &link).await,
        Ok(()) | Err(ControllerError::NotLeading)
    ));
}

#[tokio::test]
async fn a_new_leader_finishes_a_recorded_stop() {
    let world = World::new();
    let old = world.controller(1, incarnation(1));
    let admission = world.admission(&old);
    let link = Link::default();
    let first = asked(old.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    link.connect(&first);
    old.sleep(CHAT, person(), &link).await.unwrap();
    world.provider.start(&first).await.unwrap();

    let new = world.controller(2, incarnation(1));
    for _ in 0..6 {
        new.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert!(world.provider.state(&first).await.unwrap().at_rest());
}

#[tokio::test]
async fn a_snapshot_asked_at_an_older_revision_is_dropped_and_deleted() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();

    struct RacingLink<'a> {
        inner: Link,
        store: &'a MemorySandboxStore,
    }
    #[async_trait]
    impl RunnerLink for RacingLink<'_> {
        fn presence(&self, key: &InstanceKey) -> Presence {
            self.inner.presence(key)
        }
        fn close(&self, key: &InstanceKey, why: Closing) {
            self.inner.close(key, why);
        }
        fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
            self.inner.hold_runs(key)
        }
        fn release_runs(&self, key: &InstanceKey, hold: RunHold) {
            self.inner.release_runs(key, hold);
        }
        async fn snapshot(
            &self,
            key: &InstanceKey,
            hold: RunHold,
            upload: Option<nessa_sandbox::application::PresignedUpload>,
        ) -> Result<RunnerSnapshot, ControllerError> {
            let stored = self.store.load(&key.sandbox).unwrap().unwrap();
            self.store
                .apply(
                    Epoch::new(1).unwrap(),
                    &key.sandbox,
                    Some(stored.revision),
                    &stored.record,
                )
                .unwrap();
            self.inner.snapshot(key, hold, upload).await
        }
    }
    let link = RacingLink {
        inner: Link::default(),
        store: &world.store,
    };
    link.inner.connect(&first);
    assert_eq!(
        controller.sleep(CHAT, person(), &link).await.unwrap_err(),
        ControllerError::Raced
    );
    assert!(matches!(world.record().state, SandboxState::Awake { .. }));
    assert_eq!(world.record().snapshot, None);
    assert!(link.inner.connected(&first), "nothing was stopped");
}

#[tokio::test]
async fn a_credential_differing_from_the_hello_in_any_claim_is_refused() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let key = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&key).await;
    let hello = world.hello(&key, 1);
    let nonce = InstanceNonce([1; 16]);
    let now = world.clock.load(Ordering::SeqCst);
    let exp = now + 60_000;
    let tokens = |deployment: &str, cell: &str| {
        RunnerTokens::new(
            world.signer.clone(),
            DeploymentId::new(deployment).unwrap(),
            CellId::new(cell).unwrap(),
        )
    };
    let ours = tokens("acme", "cell-1");
    let other_sandbox = InstanceKey {
        sandbox: SandboxId::for_conversation("7e6d5c4b-3a29-4817-8f6e-5d4c3b2a1908").unwrap(),
        ..key.clone()
    };
    let other_store = InstanceKey {
        store: incarnation(9),
        ..key.clone()
    };
    let other_generation = InstanceKey {
        generation: key.generation.next().unwrap(),
        ..key.clone()
    };
    let bootstrap: Vec<(&str, String)> = vec![
        ("sandbox", ours.bootstrap(&other_sandbox, exp).unwrap()),
        ("store", ours.bootstrap(&other_store, exp).unwrap()),
        (
            "generation",
            ours.bootstrap(&other_generation, exp).unwrap(),
        ),
        (
            "deployment",
            tokens("other", "cell-1").bootstrap(&key, exp).unwrap(),
        ),
        (
            "cell",
            tokens("acme", "cell-2").bootstrap(&key, exp).unwrap(),
        ),
        ("expiry", ours.bootstrap(&key, now).unwrap()),
    ];
    let session: Vec<(&str, String)> = vec![
        ("sandbox", ours.session(&other_sandbox, nonce, exp).unwrap()),
        ("store", ours.session(&other_store, nonce, exp).unwrap()),
        (
            "generation",
            ours.session(&other_generation, nonce, exp).unwrap(),
        ),
        (
            "instance",
            ours.session(&key, InstanceNonce([2; 16]), exp).unwrap(),
        ),
        (
            "deployment",
            tokens("other", "cell-1").session(&key, nonce, exp).unwrap(),
        ),
        ("expiry", ours.session(&key, nonce, now).unwrap()),
    ];
    let swapped = {
        let token = ours.session(&key, nonce, exp).unwrap();
        let (_, rest) = token.split_once('.').unwrap();
        format!("nsb1.{rest}")
    };
    for (claim, credential) in bootstrap
        .into_iter()
        .chain(session)
        .chain([("kind", swapped)])
    {
        let mut presented = hello.clone();
        presented.credential = Secret(credential);
        assert_eq!(
            admission.admit(&presented).await.unwrap_err().0,
            RefusedReason::BadCredential,
            "a credential naming another {claim}"
        );
    }
    for credential in [
        ours.bootstrap(&key, exp).unwrap(),
        ours.session(&key, nonce, exp).unwrap(),
    ] {
        let mut presented = hello.clone();
        presented.credential = Secret(credential);
        assert!(admission.admit(&presented).await.is_ok());
    }
}

#[tokio::test]
async fn a_lost_runner_whose_instance_was_stopped_still_sleeps_with_its_disk() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&first, "src/lib.rs", b"work the provider stopped")
        .unwrap();
    let digest = world.provider.workspace_digest(&first).unwrap();
    world.provider.stop(&first).await.unwrap();
    for _ in 0..4 {
        if world.provider.state(&first).await.unwrap() == InstanceState::Stopped {
            break;
        }
    }

    *link.absent.lock().unwrap() = Duration::from_secs(120);
    world.advance(Duration::from_secs(120));
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(
        swept.abandoned.len(),
        1,
        "a stopped instance still has its disk"
    );
    assert!(world.record().snapshot.is_some());
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    let second = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&second).await;
    assert_eq!(world.provider.workspace_digest(&second).unwrap(), digest);
}

fn actions(world: &World) -> Vec<(SandboxAction, Initiator)> {
    world
        .audit
        .events()
        .into_iter()
        .filter(|event| event.effect.is_none())
        .map(|event| (event.action, event.initiator))
        .collect()
}

fn effects(world: &World) -> Vec<(SandboxAction, InstanceKey, SandboxEffect)> {
    world
        .audit
        .events()
        .into_iter()
        .filter_map(|event| Some((event.action, event.instance, event.effect?)))
        .collect()
}

#[tokio::test]
async fn every_transition_is_audited_with_its_initiator_and_what_it_replaced() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    link.connect(&first);
    controller.reset(CHAT, person(), &link).await.unwrap();
    controller.destroy(CHAT, person(), &link).await.unwrap();
    assert_eq!(
        actions(&world),
        vec![
            (SandboxAction::Wake, person()),
            (SandboxAction::Admit, Initiator::Runner(first.clone())),
            (SandboxAction::Reset, person()),
            (SandboxAction::Destroy, person()),
        ]
    );
    let events: Vec<_> = world
        .audit
        .events()
        .into_iter()
        .filter(|event| event.effect.is_none())
        .collect();
    let reset = &events[2];
    assert_eq!(reset.sandbox, first.sandbox);
    assert_eq!(
        reset.before.as_ref().map(|record| record.instance_key()),
        Some(first.clone()),
        "the reset keeps the generation it retired"
    );
    assert!(matches!(
        reset.before.as_ref().map(|record| &record.state),
        Some(SandboxState::Awake { .. })
    ));
    assert_eq!(
        reset.after.as_ref().map(|record| &record.state),
        Some(&SandboxState::Asleep)
    );
    assert!(reset.revision.is_some());
    assert_eq!(
        events[3].after.as_ref().map(|record| &record.state),
        Some(&SandboxState::Destroying)
    );
    assert!(effects(&world).contains(&(
        SandboxAction::Reset,
        first.clone(),
        SandboxEffect {
            kind: EffectKind::DestroyInstance,
            outcome: EffectOutcome::Confirmed,
        }
    )));
}

#[tokio::test]
async fn a_lost_wake_and_its_orphan_are_audited_as_the_leaders() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.advance(Duration::from_secs(200));
    controller.sweep(&link).await.unwrap();
    assert_eq!(
        actions(&world)[1..],
        [(SandboxAction::WakeTimedOut, Initiator::Leader)]
    );
    let orphan = world
        .audit
        .events()
        .into_iter()
        .find(|event| event.action == SandboxAction::SweepOrphan)
        .unwrap();
    assert_eq!(orphan.initiator, Initiator::Leader);
    assert_eq!(orphan.instance, first);
    assert_eq!(
        orphan.effect,
        Some(SandboxEffect {
            kind: EffectKind::DestroyInstance,
            outcome: EffectOutcome::Confirmed,
        })
    );
}

#[tokio::test]
async fn a_failing_audit_fails_the_reset_but_the_cleanup_still_runs() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    world.audit.fail(true);
    assert!(matches!(
        controller.reset(CHAT, person(), &link).await,
        Err(ControllerError::Audit { also: None, .. })
    ));
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert_eq!(
        world.provider.state(&first).await.unwrap(),
        InstanceState::Gone,
        "the retired instance is destroyed although its audit failed"
    );
    assert!(matches!(
        controller.destroy(CHAT, person(), &link).await,
        Err(ControllerError::Audit { also: None, .. })
    ));
    assert_eq!(world.record().state, SandboxState::Destroying);
}

#[tokio::test]
async fn an_orphan_whose_destroy_is_unconfirmed_is_audited_as_such_and_not_counted() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.advance(Duration::from_secs(200));
    world.provider.lose_next_answer();
    let swept = controller.sweep(&link).await.unwrap();
    assert!(!swept.destroyed.contains(&first));
    let orphan = world
        .audit
        .events()
        .into_iter()
        .find(|event| event.action == SandboxAction::SweepOrphan)
        .unwrap();
    assert!(matches!(
        orphan.effect,
        Some(SandboxEffect {
            kind: EffectKind::DestroyInstance,
            outcome: EffectOutcome::Failed(_),
        })
    ));
}

#[tokio::test]
async fn one_sandbox_failing_its_sweep_does_not_stop_the_others() {
    const OTHER: &str = "1c8d3f5a-2b3c-4d5e-9f0a-b1c2d3e4f5a6";
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    world
        .provider
        .write_workspace(&first, "big.bin", &vec![7; 2 << 20])
        .unwrap();
    let other = asked(controller.wake(OTHER, person()).await.unwrap());
    *link.absent.lock().unwrap() = Duration::from_secs(200);
    world.advance(Duration::from_secs(200));
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(
        swept
            .failed
            .iter()
            .map(|(sandbox, _)| sandbox.clone())
            .collect::<Vec<_>>(),
        vec![first.sandbox.clone()],
        "the oversized workspace is reported"
    );
    assert_eq!(swept.timed_out, vec![other.sandbox.clone()]);
    assert!(
        swept.destroyed.contains(&other),
        "orphans are still collected"
    );
}

#[tokio::test]
async fn a_wake_a_sleep_and_the_next_wake_are_each_measured_once() {
    let (world, measured) = World::metered();
    let provider = world.provider.capabilities().kind;
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    assert_eq!(
        measured.take(),
        vec![
            SandboxMeasure::Wake { provider },
            SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::ProviderStart,
                millis: 0,
            },
        ]
    );
    world.boot(&first).await;
    world.advance(Duration::from_millis(1_200));
    let phase = |phase, millis| SandboxMeasure::WakePhase {
        provider,
        phase,
        millis,
    };
    let timed = |nonce| {
        let mut hello = world.hello(&first, nonce);
        hello.timings = nessa_protocol::sandbox_runner::HelloTimings {
            setup_ms: 700,
            restore_ms: 500,
            dial_ms: 40,
        };
        hello
    };
    let mut foreign = timed(1);
    foreign.protocol = "another build".to_owned();
    assert!(admission.admit(&foreign).await.is_err());
    assert_eq!(
        measured.take(),
        vec![SandboxMeasure::HelloRefused {
            provider,
            reason: RefusedReason::ProtocolMismatch,
        }]
    );
    admission.admit(&timed(1)).await.unwrap();
    assert_eq!(
        measured.take(),
        vec![
            phase(WakePhase::Hello, 1_200),
            phase(WakePhase::RunnerSetup, 700),
            phase(WakePhase::Restore, 500),
            phase(WakePhase::Dial, 40),
        ]
    );
    let mut again = timed(1);
    again.adopted = Some(1);
    admission.admit(&again).await.unwrap();
    assert_eq!(
        measured.take(),
        vec![],
        "a hello of a runner already adopted is no wake"
    );
    admission.adopted_after(15);
    assert_eq!(measured.take(), vec![phase(WakePhase::Adopt, 15)]);
    link.connect(&first);
    world.advance(Duration::from_secs(90));
    let snapshot = controller.sleep(CHAT, person(), &link).await.unwrap();
    assert_eq!(
        measured.take(),
        vec![
            SandboxMeasure::SnapshotTaken {
                provider,
                millis: 0,
            },
            SandboxMeasure::Awake {
                provider,
                millis: 90_000,
            },
            SandboxMeasure::Snapshot {
                provider,
                bytes: snapshot.bytes,
            },
        ]
    );
    for _ in 0..4 {
        controller.sweep(&link).await.unwrap();
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert_eq!(
        measured.take(),
        vec![SandboxMeasure::OrphanSwept { provider }]
    );
    asked(controller.wake(CHAT, person()).await.unwrap());
    assert_eq!(
        measured.take(),
        vec![
            SandboxMeasure::Wake { provider },
            SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::ProviderStart,
                millis: 0,
            },
        ]
    );
}

#[tokio::test]
async fn a_lost_wake_and_its_swept_orphan_are_measured() {
    let (world, measured) = World::metered();
    let provider = world.provider.capabilities().kind;
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    asked(controller.wake(CHAT, person()).await.unwrap());
    measured.take();
    world.advance(Duration::from_secs(200));
    let swept = controller.sweep(&link).await.unwrap();
    assert_eq!(swept.destroyed.len(), 1);
    assert_eq!(
        measured.take(),
        vec![
            SandboxMeasure::LostWake { provider },
            SandboxMeasure::OrphanSwept { provider },
        ]
    );
}

#[tokio::test]
async fn a_write_the_audit_refuses_is_not_measured() {
    let (world, measured) = World::metered();
    let controller = world.controller(1, incarnation(1));
    world.audit.fail(true);
    assert!(controller.wake(CHAT, person()).await.is_err());
    assert!(measured
        .take()
        .iter()
        .all(|measure| !matches!(measure, SandboxMeasure::Wake { .. })));
}

fn of_chat(lines: Vec<String>) -> Vec<String> {
    let chat = format!(" conversation={CHAT}");
    lines
        .into_iter()
        .map(|line| {
            assert!(line.contains(&chat), "{line}");
            line.replacen(&chat, "", 1)
        })
        .collect()
}

#[tokio::test]
async fn spec_devrun_010_a_sandbox_tells_what_was_saved_and_what_was_lost() {
    let world = only_the_runner_snapshots();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let told = told_lines_in(async {
        let first = asked(controller.wake(CHAT, person()).await.unwrap());
        world.boot(&first).await;
        admission.admit(&world.hello(&first, 1)).await.unwrap();
        admission.admit(&world.hello(&first, 1)).await.unwrap();
        link.connect(&first);
        controller.sleep(CHAT, person(), &link).await.unwrap();
        for _ in 0..4 {
            controller.sweep(&link).await.unwrap();
        }
        let second = asked(controller.wake(CHAT, person()).await.unwrap());
        world.boot(&second).await;
        admission.admit(&world.hello(&second, 1)).await.unwrap();
        *link.absent.lock().unwrap() = Duration::from_secs(400);
        world.advance(Duration::from_secs(400));
        for _ in 0..4 {
            controller.sweep(&link).await.unwrap();
        }
        controller.reset(CHAT, person(), &link).await.unwrap();
        controller.destroy(CHAT, person(), &link).await.unwrap();
    })
    .await;
    assert_eq!(
        of_chat(told),
        [
            "sandbox.wake_requested machine=1 last_save=none",
            "sandbox.awake machine=1",
            "sandbox.reconnected machine=1",
            "sandbox.work_saved machine=1 cause=sleep",
            "sandbox.asleep machine=1",
            "sandbox.machine_destroyed machine=1 cause=left_over",
            "sandbox.wake_requested machine=2 last_save=kept",
            "sandbox.awake machine=2",
            "sandbox.work_lost machine=2 cause=runner_lost last_save=kept",
            "sandbox.asleep machine=2",
            "sandbox.machine_destroyed machine=2 cause=left_over",
            "sandbox.reset machine=2",
            "sandbox.machine_not_found machine=2 cause=reset",
            "sandbox.save_delete_asked machine=2 cause=reset",
            "sandbox.destroying machine=2",
            "sandbox.machine_not_found machine=2 cause=destroy",
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_machine_left_running_is_told_once_until_it_is_gone() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let link = Link::default();
    let told = told_lines_in(async {
        asked(controller.wake(CHAT, person()).await.unwrap());
        world.advance(Duration::from_secs(200));
        world.provider.lose_next_answer();
        controller.sweep(&link).await.unwrap();
        let left = world.audit.events().pop().unwrap();
        let ended = |outcome| SandboxAuditEvent {
            effect: Some(SandboxEffect {
                kind: EffectKind::DestroyInstance,
                outcome,
            }),
            ..left.clone()
        };
        let audit = TellingAudit::new(Arc::new(world.audit.clone()));
        audit.record(ended(EffectOutcome::Uncertain)).unwrap();
        audit.record(ended(EffectOutcome::Uncertain)).unwrap();
        audit.record(ended(EffectOutcome::Confirmed)).unwrap();
        audit.record(ended(EffectOutcome::Uncertain)).unwrap();
        world.audit.fail(true);
        audit.record(ended(EffectOutcome::Confirmed)).unwrap_err();
    })
    .await;
    assert_eq!(
        of_chat(told),
        [
            "sandbox.wake_requested machine=1 last_save=none",
            "sandbox.wake_failed machine=1 failure=timed_out",
            "sandbox.machine_not_destroyed machine=1 cause=left_over",
            "sandbox.machine_not_destroyed machine=1 cause=left_over",
            "sandbox.machine_destroyed machine=1 cause=left_over",
            "sandbox.machine_not_destroyed machine=1 cause=left_over",
        ]
    );
}

#[test]
fn spec_devrun_010_a_check_that_fails_is_told_once_until_it_works() {
    let sandbox = SandboxId::for_conversation(CHAT).unwrap();
    let stuck = || {
        Ok(Swept {
            failed: vec![(sandbox.clone(), ControllerError::Runner("gone".to_owned()))],
            ..Swept::default()
        })
    };
    let away = || {
        Err(ControllerError::Provider(SandboxError::Unavailable(
            "https://machines.example/ana".to_owned(),
        )))
    };
    let fine = || Ok(Swept::default());
    let told = Told::new();
    let run = told.begin();
    let mut checks = SweepChecks::default();
    let mut round = |swept: Result<Swept, ControllerError>| {
        let before = told.in_run(&run).len();
        checks
            .after(&swept)
            .into_iter()
            .for_each(|fact| run.raise(fact));
        told.in_run(&run).split_off(before)
    };
    let failed_here = format!("sandbox.check_failed conversation={CHAT} cause=runner");
    assert!(round(fine()).is_empty());
    assert_eq!(round(stuck()), [failed_here]);
    assert!(round(stuck()).is_empty());
    assert_eq!(round(away()), ["sandbox.check_failed cause=provider"]);
    assert!(round(Err(ControllerError::NotLeading)).is_empty());
    assert!(round(away()).is_empty());
    assert_eq!(round(stuck()), ["sandbox.check_works_again"]);
    assert_eq!(
        round(fine()),
        [format!("sandbox.check_works_again conversation={CHAT}")]
    );
    assert!(round(fine()).is_empty());
    let unread = || {
        Ok(Swept {
            uploads_unread: Some("https://saves.example/ana".to_owned()),
            ..Swept::default()
        })
    };
    assert_eq!(round(unread()), ["sandbox.check_failed cause=saves_unread"]);
    assert!(round(unread()).is_empty());
    assert_eq!(round(fine()), ["sandbox.check_works_again"]);
}

#[tokio::test]
async fn spec_devrun_010_a_machine_that_went_away_by_itself_is_told_as_lost_work() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let told = told_lines_in(async {
        let first = asked(controller.wake(CHAT, person()).await.unwrap());
        world.boot(&first).await;
        admission.admit(&world.hello(&first, 1)).await.unwrap();
        world.provider.destroy(&first).await.unwrap();
        *link.absent.lock().unwrap() = Duration::from_secs(100);
        world.advance(Duration::from_secs(100));
        for _ in 0..3 {
            controller.sweep(&link).await.unwrap();
        }
        let restored = world.controller(2, incarnation(2));
        restored.wake(CHAT, person()).await.unwrap();
    })
    .await;
    assert_eq!(
        of_chat(told),
        [
            "sandbox.wake_requested machine=1 last_save=none",
            "sandbox.awake machine=1",
            "sandbox.work_lost machine=1 cause=machine_gone last_save=none",
            "sandbox.taken_over machine=1 last_save=none",
            "sandbox.wake_requested machine=2 last_save=none",
        ]
    );
}

#[test]
fn spec_devrun_010_a_step_that_was_done_is_not_told_as_failed_when_its_audit_is_full() {
    let full = |also: Option<ControllerError>| ControllerError::Audit {
        failure: SandboxAuditError("full".to_owned()),
        also: also.map(Box::new),
    };
    assert_eq!(full(None).left_undone(), None);
    assert_eq!(full(Some(ControllerError::Raced)).left_undone(), None);
    let runner = ControllerError::Runner("gone".to_owned());
    assert_eq!(full(Some(runner)).left_undone(), Some("runner"));
}

#[tokio::test]
async fn spec_devrun_010_a_machine_the_cloud_refuses_to_stop_is_told_until_it_stops() {
    let world = World::new();
    let controller = world.controller(1, incarnation(1));
    let admission = world.admission(&controller);
    let link = Link::default();
    let first = asked(controller.wake(CHAT, person()).await.unwrap());
    world.boot(&first).await;
    admission.admit(&world.hello(&first, 1)).await.unwrap();
    link.connect(&first);
    world.provider.refuse_stops(true);
    controller.sleep(CHAT, person(), &link).await.unwrap();
    let mut checks = SweepChecks::default();
    let told = Told::new();
    let run = told.begin();
    for refuse in [true, true, false, false, false] {
        world.provider.refuse_stops(refuse);
        let swept = controller.sweep(&link).await;
        for fact in checks.after(&swept) {
            run.raise(fact);
        }
    }
    assert_eq!(world.record().state, SandboxState::Asleep);
    assert_eq!(
        told.in_run(&run),
        [
            format!("sandbox.check_failed conversation={CHAT} cause=provider"),
            format!("sandbox.check_works_again conversation={CHAT}"),
        ]
    );
}
