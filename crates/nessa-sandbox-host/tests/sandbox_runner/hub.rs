use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use nessa_agent_launch::{
    protocol::{MintAnswer, MintRefusal, MintRequest},
    spec::EgressProvider,
};
use nessa_auth_ports::domain::{
    AppNamespace, GroupId, OrganizationId, Owner, OwnerRef, PrincipalId,
};
use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;
use nessa_deployment::{CellId, DeploymentId, Epoch, StoreIncarnation};
use nessa_protocol::sandbox_runner::{
    self, GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal, Hello, Keepalive,
    LeaderFrame, RefusedReason, RunnerFrame, Secret, Snapshotted,
};
use nessa_sandbox::application::RunHold;
use nessa_sandbox::{
    application::{
        AdoptionConfig, Budgets, ControllerParts, ControllerTerm, EgressAllowSet, EgressCandidate,
        EgressError, EgressHostPolicy, EgressOrigin, EgressVerdict, Initiator, InstanceState,
        IssueError, NativeSnapshots, Presence, ProfileGitHosts, RunnerAdmission, RunnerLink,
        RunnerTokens, SandboxController, SandboxProvider, SandboxState, SandboxStore, SpecTemplate,
        TellingAudit, Woken, WorkloadCertificate, WorkloadIssuer, BOOTSTRAP_TOKEN,
    },
    infrastructure::{
        write_test_root, MemoryProvider, MemoryRunnerTokenSigner, MemorySandboxAudit,
        MemorySandboxSecrets, MemorySandboxStore, SecretWorkloadIssuer,
    },
    EgressRule, HostName, ImageRef, InstanceKey, InstanceNonce, SandboxSize,
};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};

use super::*;

const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

fn person() -> Initiator {
    Initiator::Person("user:ana".to_owned())
}

type Client =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct OpenPolicy(Arc<Gate>);

#[async_trait]
impl EgressHostPolicy for OpenPolicy {
    async fn decide(
        &self,
        _conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        if self.0.forbidding.load(Ordering::SeqCst) && candidate.host.as_str() == "github.com" {
            return Ok(EgressVerdict::Forbidden {
                policies: vec!["closed".to_owned()],
            });
        }
        Ok(EgressVerdict::Allowed {
            policies: vec!["open".to_owned()],
        })
    }
}

#[derive(Default)]
struct Gate {
    failing: std::sync::atomic::AtomicBool,
    closed: std::sync::atomic::AtomicBool,
    moved: std::sync::atomic::AtomicBool,
    forbidding: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    open: tokio::sync::Notify,
}

struct GitHub {
    gate: Arc<Gate>,
}

#[async_trait]
impl ProfileGitHosts for GitHub {
    async fn github_hosts(&self, _conversation: &str) -> Result<Vec<HostName>, EgressError> {
        if self.gate.closed.swap(false, Ordering::SeqCst) {
            self.gate.entered.notify_one();
            self.gate.open.notified().await;
        }
        if self.gate.failing.load(Ordering::SeqCst) {
            return Err(EgressError("connectors unavailable".to_owned()));
        }
        let mut hosts = vec![HostName::new("github.com").unwrap()];
        if self.gate.moved.load(Ordering::SeqCst) {
            hosts.push(HostName::new("ghe.example").unwrap());
        }
        Ok(hosts)
    }
}

struct GatedIssuer {
    inner: SecretWorkloadIssuer,
    gate: Arc<Gate>,
}

#[async_trait]
impl WorkloadIssuer for GatedIssuer {
    async fn issue(
        &self,
        key: &InstanceKey,
        deployment: &DeploymentId,
        ttl: Duration,
    ) -> Result<WorkloadCertificate, IssueError> {
        if self.gate.closed.load(Ordering::SeqCst) {
            self.gate.entered.notify_one();
            self.gate.open.notified().await;
        }
        self.inner.issue(key, deployment, ttl).await
    }
}

#[derive(Default)]
struct Recorded(
    std::sync::Mutex<Vec<RunnerFrame>>,
    std::sync::Mutex<Vec<u64>>,
);

impl RunnerFrames for Recorded {
    fn frame(&self, _key: &InstanceKey, connection: u64, frame: RunnerFrame) {
        if matches!(frame, RunnerFrame::Hello(_)) {
            self.1.lock().unwrap().push(connection);
        }
        self.0.lock().unwrap().push(frame);
    }

    fn closed(&self, _key: &InstanceKey, _connection: u64) {}
}

struct World {
    store: MemorySandboxStore,
    provider: Arc<MemoryProvider>,
    controller: Arc<SandboxController>,
    hub: Arc<RunnerHub>,
    gate: Arc<Gate>,
    hosts: Arc<Gate>,
    frames: Arc<Recorded>,
    runs: Option<Arc<SandboxRuns>>,
    audit: MemorySandboxAudit,
    clock: Arc<AtomicU64>,
    address: std::net::SocketAddr,
}

impl World {
    async fn new(timing: HubTiming) -> Self {
        Self::build(timing, None, Arc::new(NoModelAccounts)).await
    }

    async fn with_runs(timing: HubTiming, runs: RunTiming) -> Self {
        Self::build(timing, Some(runs), Arc::new(NoModelAccounts)).await
    }

    async fn minting(minter: Arc<dyn TurnTokenMinter>) -> Self {
        Self::build(HubTiming::default(), None, minter).await
    }

    async fn build(
        timing: HubTiming,
        run_timing: Option<RunTiming>,
        minter: Arc<dyn TurnTokenMinter>,
    ) -> Self {
        let secrets = Arc::new(MemorySandboxSecrets::new());
        write_test_root(secrets.as_ref()).unwrap();
        let store = MemorySandboxStore::new();
        let provider = Arc::new(MemoryProvider::with_secrets(1 << 20, secrets.clone()));
        let deployment = DeploymentId::new("acme").unwrap();
        let cell = CellId::new("cell-1").unwrap();
        let clock = Arc::new(AtomicU64::new(1_000_000));
        let hosts = Arc::new(Gate::default());
        let frames = Arc::new(Recorded::default());
        let audit = MemorySandboxAudit::new();
        let controller = SandboxController::new(ControllerParts {
            term: ControllerTerm {
                epoch: Epoch::new(3).unwrap(),
                store: StoreIncarnation::from_bytes([1; 16]),
                deployment: deployment.clone(),
                cell: cell.clone(),
            },
            store: Arc::new(store.same_database()),
            provider: provider.clone(),
            secrets: secrets.clone(),
            tokens: RunnerTokens::new(
                Arc::new(MemoryRunnerTokenSigner::generate().unwrap()),
                deployment,
                cell,
            ),
            egress: EgressAllowSet::new(
                Arc::new(GitHub {
                    gate: hosts.clone(),
                }),
                Arc::new(OpenPolicy(hosts.clone())),
                Arc::new(MemorySandboxAudit::new()),
            ),
            uploads: Arc::new(NativeSnapshots),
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
            budgets: Budgets {
                wake: Duration::from_secs(20),
                lost_runner: Duration::from_secs(90),
                give_up: Duration::from_secs(300),
            },
            clock: {
                let clock = clock.clone();
                Arc::new(move || clock.load(Ordering::SeqCst))
            },
            audit: Arc::new(TellingAudit::new(Arc::new(audit.clone()))),
        });
        controller.acquire().unwrap();
        let controller = Arc::new(controller);
        let gate = Arc::new(Gate::default());
        let admission = Arc::new(RunnerAdmission::new(
            controller.clone(),
            Arc::new(GatedIssuer {
                inner: SecretWorkloadIssuer::new(secrets.clone()),
                gate: gate.clone(),
            }),
            AdoptionConfig {
                proxy: "https://egress.acme.example".to_owned(),
                idle_report_ms: 30_000,
            },
        ));
        let runs = run_timing.map(|run_timing| {
            SandboxRuns::new(
                controller.clone(),
                Arc::new(audit.clone()),
                None,
                run_timing,
            )
        });
        let sink: Arc<dyn RunnerFrames> = match &runs {
            Some(runs) => runs.clone(),
            None => frames.clone(),
        };
        let hub = Arc::new(RunnerHub::new(
            admission,
            minter,
            Arc::new(NoGithubInstallations),
            sink,
            timing,
        ));
        if let Some(runs) = &runs {
            runs.attach(&hub);
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let routes = router(
            hub.clone(),
            nessa_browser_sessions::served_origin::ServedOrigin::Loopback,
        );
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        Self {
            store,
            provider,
            controller,
            hub,
            gate,
            hosts,
            frames,
            runs,
            audit,
            clock,
            address,
        }
    }

    async fn woken(&self) -> InstanceKey {
        let key = match self.controller.wake(CHAT, person()).await.unwrap() {
            Woken::Asked(key) => key,
            other => panic!("expected a new generation, got {other:?}"),
        };
        for _ in 0..4 {
            if self.provider.state(&key).await.unwrap() == InstanceState::Running {
                return key;
            }
        }
        panic!("{key} never came up");
    }

    fn hello(&self, key: &InstanceKey) -> Hello {
        let environment = self.provider.runner_environment(key).unwrap();
        Hello {
            protocol: sandbox_runner::fingerprint(),
            build: "test".to_owned(),
            sandbox: key.sandbox.as_str().to_owned(),
            store_incarnation: key.store.to_string(),
            generation: key.generation.get(),
            instance: InstanceNonce([7; 16]).to_string(),
            credential: Secret(environment[BOOTSTRAP_TOKEN].clone()),
            adopted: None,
            runs: Vec::new(),
            timings: nessa_protocol::sandbox_runner::HelloTimings::default(),
        }
    }

    async fn dial(&self, origin: Option<&str>) -> Result<Client, u16> {
        let mut request = format!("ws://{}{}", self.address, SANDBOX_RUNNER_PATH)
            .into_client_request()
            .unwrap();
        if let Some(origin) = origin {
            request
                .headers_mut()
                .insert("origin", origin.parse().unwrap());
        }
        match tokio_tungstenite::connect_async(request).await {
            Ok((client, _)) => Ok(client),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                Err(response.status().as_u16())
            }
            Err(error) => panic!("dial failed: {error}"),
        }
    }

    async fn adopted(&self, key: &InstanceKey) -> Client {
        let mut client = self.dial(None).await.unwrap();
        send(&mut client, RunnerFrame::Hello(self.hello(key))).await;
        match next(&mut client).await {
            Some(LeaderFrame::Adopt(_)) => client,
            other => panic!("expected adopt, got {other:?}"),
        }
    }
}

async fn send(client: &mut Client, frame: RunnerFrame) {
    let text = String::from_utf8(frame.encode().unwrap()).unwrap();
    client.send(Message::Text(text.into())).await.unwrap();
}

async fn next(client: &mut Client) -> Option<LeaderFrame> {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(10), client.next())
            .await
            .expect("the hub answered in time")?
            .ok()?;
        match message {
            Message::Text(text) => {
                let frame = LeaderFrame::decode(text.as_bytes()).unwrap();
                if matches!(frame, LeaderFrame::Keepalive(_)) {
                    continue;
                }
                return Some(frame);
            }
            Message::Close(_) => return None,
            _ => continue,
        }
    }
}

fn mint(epoch: u64, incarnation: String, conversation: &str) -> RunnerFrame {
    RunnerFrame::TurnTokenMint(MintRequest {
        request: "mint-1".to_owned(),
        conversation_id: conversation.to_owned(),
        execution_id: "execution-1".to_owned(),
        run_epoch: 1,
        epoch,
        store_incarnation: incarnation,
        provider: EgressProvider::Anthropic,
    })
}

fn git(epoch: u64, conversation: &str, host: &str) -> RunnerFrame {
    RunnerFrame::GitCredentialMint(GitCredentialMint {
        request: "git-1".to_owned(),
        run: None,
        cmd_epoch: epoch,
        conversation: conversation.to_owned(),
        host: host.to_owned(),
    })
}

struct RunningFacts;

#[async_trait]
impl RunningTurnFacts for RunningFacts {
    async fn facts(
        &self,
        conversation: &str,
        execution: &str,
    ) -> Option<nessa_agent_launch::protocol::TurnFactsRecord> {
        use nessa_agent_launch::protocol::{
            OriginKind, Payer, PayerKind, TurnAccounts, TurnFactsRecord, TURN_FACTS_VERSION,
        };
        (conversation == CHAT && execution == "execution-1").then(|| TurnFactsRecord {
            v: TURN_FACTS_VERSION,
            owning_team: "g_red".into(),
            payer: Payer {
                kind: PayerKind::Team,
                group: "g_red".into(),
                fallback: false,
            },
            accounts: TurnAccounts {
                organization: "org_1".into(),
                team: Some("g_red".into()),
                person: "p_ana".into(),
            },
            initiator: "p_ana".into(),
            origin_kind: OriginKind::Person,
            profile: "pf_abcdefg234".into(),
            profile_revision: 4,
            agent: "claude".into(),
            model: "the-model".into(),
            prices: nessa_agent_launch::protocol::TurnPrices {
                digest: "ab".repeat(32),
            },
        })
    }
}

struct ClaimsAsToken;

impl nessa_model_egress::application::TurnTokenMint for ClaimsAsToken {
    fn mint(
        &self,
        claims: &nessa_agent_launch::protocol::TurnTokenClaims,
    ) -> Result<String, nessa_model_egress::application::MintError> {
        Ok(serde_json::to_string(claims).unwrap())
    }
}

fn running_mint(execution: &str, run_epoch: u64, provider: EgressProvider) -> RunnerFrame {
    RunnerFrame::TurnTokenMint(MintRequest {
        request: "mint-1".to_owned(),
        conversation_id: CHAT.to_owned(),
        execution_id: execution.to_owned(),
        run_epoch,
        epoch: 3,
        store_incarnation: StoreIncarnation::from_bytes([1; 16]).to_string(),
        provider,
    })
}

#[tokio::test]
async fn spec_ttoken_001_a_running_team_turn_gets_a_token_naming_its_sandbox() {
    let world = World::minting(Arc::new(TeamTurnTokens::new(
        Arc::new(RunningFacts),
        Arc::new(ClaimsAsToken),
        Duration::from_secs(60),
    )))
    .await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    send(
        &mut client,
        running_mint("execution-1", 3, EgressProvider::Anthropic),
    )
    .await;
    let Some(LeaderFrame::TurnToken(MintAnswer::Issued { token, .. })) = next(&mut client).await
    else {
        panic!("expected a token");
    };
    let claims: nessa_agent_launch::protocol::TurnTokenClaims =
        serde_json::from_str(&token).unwrap();
    let deployment = DeploymentId::new("acme").unwrap();
    assert_eq!(claims.workload, key.workload_name(&deployment));
    assert_eq!(claims.deployment, "acme");
    assert_eq!(claims.turn, "execution-1");
    assert_eq!(claims.conversation, CHAT);
    assert_eq!(claims.owning_group, "g_red");
    assert_eq!(claims.prices.digest, "ab".repeat(32));
    assert_eq!(claims.run_epoch, 3);
    for (frame, expected) in [
        (
            running_mint("execution-2", 3, EgressProvider::Anthropic),
            MintRefusal::RunNotLive,
        ),
        (
            running_mint("execution-1", 3, EgressProvider::Openai),
            MintRefusal::ModelAccountMissing,
        ),
        (
            running_mint("execution-1", 4, EgressProvider::Anthropic),
            MintRefusal::EpochMismatch,
        ),
    ] {
        send(&mut client, frame).await;
        match next(&mut client).await {
            Some(LeaderFrame::TurnToken(MintAnswer::Refused { reason, .. })) => {
                assert_eq!(reason, expected);
            }
            other => panic!("expected a refused mint, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn a_runner_is_adopted_with_its_certificate_and_allow_set_and_is_present() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.dial(None).await.unwrap();
    send(&mut client, RunnerFrame::Hello(world.hello(&key))).await;
    let Some(LeaderFrame::Adopt(adopt)) = next(&mut client).await else {
        panic!("expected adopt");
    };
    assert_eq!(adopt.epoch, 3);
    assert_eq!(adopt.store_incarnation, key.store.to_string());
    assert!(adopt.session.0.starts_with("nss1."));
    assert_eq!(adopt.egress_policy.git_hosts, vec!["github.com"]);
    assert_eq!(world.hub.presence(&key), Presence::Connected);
    assert!(matches!(
        world
            .store
            .load(&key.sandbox)
            .unwrap()
            .unwrap()
            .record
            .state,
        SandboxState::Awake { .. }
    ));
}

#[tokio::test]
async fn a_page_origin_is_refused_before_the_upgrade() {
    let world = World::new(HubTiming::default()).await;
    assert_eq!(
        world.dial(Some("https://evil.example")).await.err(),
        Some(403)
    );
}

#[tokio::test]
async fn a_bad_credential_or_a_first_frame_other_than_hello_is_refused() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.dial(None).await.unwrap();
    let mut hello = world.hello(&key);
    hello.credential = Secret("nsb1.AAAA.AAAA".to_owned());
    send(&mut client, RunnerFrame::Hello(hello)).await;
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::Refused(refused)) if refused.reason == RefusedReason::BadCredential
    ));
    assert_eq!(next(&mut client).await, None);

    let mut client = world.dial(None).await.unwrap();
    send(&mut client, git(3, CHAT, "github.com")).await;
    assert_eq!(next(&mut client).await, None);
    assert!(matches!(world.hub.presence(&key), Presence::AbsentFor(_)));
}

#[tokio::test]
async fn mints_are_checked_against_the_term_and_conversation_then_stubbed() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let incarnation = key.store.to_string();
    let cases = [
        (
            mint(3, StoreIncarnation::from_bytes([2; 16]).to_string(), CHAT),
            MintRefusal::IncarnationMismatch,
        ),
        (
            mint(2, incarnation.clone(), CHAT),
            MintRefusal::EpochMismatch,
        ),
        (
            mint(3, incarnation.clone(), "another"),
            MintRefusal::RunNotLive,
        ),
        (mint(3, incarnation, CHAT), MintRefusal::ModelAccountMissing),
    ];
    for (frame, expected) in cases {
        send(&mut client, frame).await;
        match next(&mut client).await {
            Some(LeaderFrame::TurnToken(MintAnswer::Refused { reason, .. })) => {
                assert_eq!(reason, expected);
            }
            other => panic!("expected a refused mint, got {other:?}"),
        }
    }
    let cases = [
        (
            git(2, CHAT, "github.com"),
            GitCredentialRefusal::EpochMismatch,
        ),
        (
            git(3, "another", "github.com"),
            GitCredentialRefusal::RunNotLive,
        ),
        (
            git(3, CHAT, "gitlab.com"),
            GitCredentialRefusal::HostNotConnected,
        ),
        (
            git(3, CHAT, "github.com"),
            GitCredentialRefusal::GithubUnavailable,
        ),
    ];
    for (frame, expected) in cases {
        send(&mut client, frame).await;
        match next(&mut client).await {
            Some(LeaderFrame::GitCredential(GitCredentialAnswer::Refused { reason, .. })) => {
                assert_eq!(reason, expected);
            }
            other => panic!("expected a refused git credential, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn sleep_snapshots_through_the_runner_and_closes_it() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let controller = world.controller.clone();
    let hub = world.hub.clone();
    let sleeping =
        tokio::spawn(async move { controller.sleep(CHAT, person(), hub.as_ref()).await });
    let Some(LeaderFrame::Snapshot(asked)) = next(&mut client).await else {
        panic!("expected a snapshot request");
    };
    assert_eq!(asked.cmd_epoch, 3);
    send(
        &mut client,
        RunnerFrame::Snapshotted(Snapshotted {
            request: asked.request,
            cmd_epoch: 3,
            bytes: 12,
            sha256: "ab".repeat(32),
            head: None,
        }),
    )
    .await;
    assert_eq!(next(&mut client).await, None, "a sleeping runner is closed");
    sleeping.await.unwrap().unwrap();
    assert!(matches!(
        world
            .store
            .load(&key.sandbox)
            .unwrap()
            .unwrap()
            .record
            .state,
        SandboxState::Stopping { .. }
    ));
    assert!(matches!(world.hub.presence(&key), Presence::AbsentFor(_)));
}

#[tokio::test]
async fn spec_hcmp_003_the_hub_answers_only_the_upload_its_runner_reported() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let hold = world.hub.hold_runs(&key).unwrap();
    let upload = nessa_sandbox::application::PresignedUpload {
        id: "upload-1".to_owned(),
        url: "https://bucket.example/upload-1".to_owned(),
        expires_at_ms: u64::MAX,
        max_bytes: 1 << 20,
    };
    let (hub, asked_key) = (world.hub.clone(), key.clone());
    let taking = tokio::spawn(async move { hub.snapshot(&asked_key, hold, Some(upload)).await });
    let Some(LeaderFrame::Snapshot(asked)) = next(&mut client).await else {
        panic!("expected a snapshot request");
    };
    assert!(world.hub.uploaded(&key, "upload-1").is_none());
    send(
        &mut client,
        RunnerFrame::Snapshotted(Snapshotted {
            request: asked.request,
            cmd_epoch: 3,
            bytes: 12,
            sha256: "ab".repeat(32),
            head: None,
        }),
    )
    .await;
    taking.await.unwrap().unwrap();
    assert_eq!(
        world
            .hub
            .uploaded(&key, "upload-1")
            .map(|taken| taken.bytes),
        Some(12)
    );
    assert!(world.hub.uploaded(&key, "upload-2").is_none());
    let mut later = key.clone();
    later.generation = nessa_sandbox::Generation::new(key.generation.get() + 1).unwrap();
    assert!(world.hub.uploaded(&later, "upload-1").is_none());
}

#[tokio::test]
async fn a_snapshot_answered_for_another_epoch_fails_the_sleep() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let controller = world.controller.clone();
    let hub = world.hub.clone();
    let sleeping =
        tokio::spawn(async move { controller.sleep(CHAT, person(), hub.as_ref()).await });
    let Some(LeaderFrame::Snapshot(asked)) = next(&mut client).await else {
        panic!("expected a snapshot request");
    };
    send(
        &mut client,
        RunnerFrame::Snapshotted(Snapshotted {
            request: asked.request,
            cmd_epoch: 2,
            bytes: 12,
            sha256: "ab".repeat(32),
            head: None,
        }),
    )
    .await;
    assert!(sleeping.await.unwrap().is_err());
    assert_eq!(
        world.hub.send(
            &key,
            LeaderFrame::RunBound(sandbox_runner::RunBound {
                run: "run-1".to_owned(),
                cmd_epoch: 3,
                execution_id: "execution-1".to_owned(),
            })
        ),
        Ok(()),
        "a sleep that gives up releases the connection's runs"
    );
    assert!(matches!(
        world
            .store
            .load(&key.sandbox)
            .unwrap()
            .unwrap()
            .record
            .state,
        SandboxState::Awake { .. }
    ));
}

#[tokio::test]
async fn reset_and_destroy_close_the_runner_with_their_reason() {
    for (destroy, reason) in [
        (false, RefusedReason::Superseded),
        (true, RefusedReason::Destroyed),
    ] {
        let world = World::new(HubTiming::default()).await;
        let key = world.woken().await;
        let mut client = world.adopted(&key).await;
        if destroy {
            world
                .controller
                .destroy(CHAT, person(), world.hub.as_ref())
                .await
                .unwrap();
        } else {
            world
                .controller
                .reset(CHAT, person(), world.hub.as_ref())
                .await
                .unwrap();
        }
        assert!(matches!(
            next(&mut client).await,
            Some(LeaderFrame::Refused(refused)) if refused.reason == reason
        ));
        assert_eq!(next(&mut client).await, None);
    }
}

#[tokio::test]
async fn a_second_connection_of_the_same_instance_replaces_the_first() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut first = world.adopted(&key).await;
    let _second = world.adopted(&key).await;
    assert_eq!(next(&mut first).await, None);
    assert_eq!(world.hub.presence(&key), Presence::Connected);
}

#[tokio::test]
async fn a_send_naming_a_replaced_connection_is_refused() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let _first = world.adopted(&key).await;
    let mut second = world.adopted(&key).await;
    let greeted = world.frames.1.lock().unwrap().clone();
    let [first_connection, second_connection] = greeted[..] else {
        panic!("expected two hellos, got {greeted:?}");
    };
    let bound = || {
        LeaderFrame::RunBound(sandbox_runner::RunBound {
            run: "run-1".to_owned(),
            cmd_epoch: 3,
            execution_id: "execution-1".to_owned(),
        })
    };
    assert_eq!(
        world.hub.send_to(&key, first_connection, bound()),
        Err(NotSent::NotConnected)
    );
    assert_eq!(world.hub.send_to(&key, second_connection, bound()), Ok(()));
    assert!(matches!(
        next(&mut second).await,
        Some(LeaderFrame::RunBound(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_silent_runner_is_closed() {
    let world = World::new(HubTiming {
        silence: Duration::from_secs(5),
        keepalive: Duration::from_secs(60),
        ..HubTiming::default()
    })
    .await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    tokio::time::advance(Duration::from_secs(6)).await;
    assert_eq!(next(&mut client).await, None);
}

struct Chats(Vec<(&'static str, Owner, bool)>);

#[async_trait]
impl SandboxConversations for Chats {
    async fn conversation(
        &self,
        conversation: &str,
    ) -> Result<Option<SandboxConversation>, EgressError> {
        Ok(self
            .0
            .iter()
            .find(|(id, _, _)| *id == conversation)
            .map(|(_, owner, deleted)| SandboxConversation {
                owner: owner.clone(),
                app_namespace: AppNamespace::DEFAULT,
                deleted: *deleted,
            }))
    }
}

#[tokio::test]
async fn cedar_egress_admits_hosts_of_the_leaders_organization_only() {
    let organization = OrganizationId::new("acme").unwrap();
    let team = Owner::new(
        organization.clone(),
        OwnerRef::Group(GroupId::new("team").unwrap()),
    );
    let foreign = Owner::person(
        OrganizationId::new("elsewhere").unwrap(),
        PrincipalId::new("someone").unwrap(),
    );
    let hosts = CedarEgressHosts::new(
        organization,
        Arc::new(Chats(vec![
            ("team-chat", team, false),
            ("foreign-chat", foreign, false),
        ])),
        Arc::new(CedarConversationAccessPolicy::new().unwrap()),
    );
    for origin in [EgressOrigin::Default, EgressOrigin::Connector] {
        let candidate = EgressCandidate {
            host: HostName::new("github.com").unwrap(),
            port: 443,
            origin,
        };
        assert!(hosts
            .decide("team-chat", &candidate)
            .await
            .unwrap()
            .allowed());
        assert_eq!(
            hosts.decide("foreign-chat", &candidate).await.unwrap(),
            EgressVerdict::NotPermitted
        );
        assert_eq!(
            hosts.decide("unknown-chat", &candidate).await.unwrap(),
            EgressVerdict::NoConversation
        );
    }
}

#[tokio::test]
async fn a_reset_while_the_certificate_is_issued_refuses_the_runner() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    world.gate.closed.store(true, Ordering::SeqCst);
    let mut client = world.dial(None).await.unwrap();
    send(&mut client, RunnerFrame::Hello(world.hello(&key))).await;
    world.gate.entered.notified().await;
    world
        .controller
        .reset(CHAT, person(), world.hub.as_ref())
        .await
        .unwrap();
    world.gate.open.notify_one();
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::Refused(refused)) if refused.reason == RefusedReason::Superseded
    ));
    assert_eq!(next(&mut client).await, None);
    assert!(matches!(world.hub.presence(&key), Presence::AbsentFor(_)));
}

#[tokio::test]
async fn no_run_is_sent_while_the_leader_awaits_the_runners_snapshot() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let bound = || {
        LeaderFrame::RunBound(sandbox_runner::RunBound {
            run: "run-1".to_owned(),
            cmd_epoch: 3,
            execution_id: "execution-1".to_owned(),
        })
    };
    assert_eq!(world.hub.send(&key, bound()), Ok(()));
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::RunBound(_))
    ));
    let controller = world.controller.clone();
    let hub = world.hub.clone();
    let sleeping =
        tokio::spawn(async move { controller.sleep(CHAT, person(), hub.as_ref()).await });
    let Some(LeaderFrame::Snapshot(asked)) = next(&mut client).await else {
        panic!("expected a snapshot request");
    };
    assert_eq!(world.hub.send(&key, bound()), Err(NotSent::Snapshotting));
    send(
        &mut client,
        RunnerFrame::Snapshotted(Snapshotted {
            request: asked.request,
            cmd_epoch: 3,
            bytes: 12,
            sha256: "ab".repeat(32),
            head: None,
        }),
    )
    .await;
    sleeping.await.unwrap().unwrap();
}

struct Unheard;

#[async_trait]
impl RunnerLink for Unheard {
    fn presence(&self, _key: &InstanceKey) -> Presence {
        Presence::Connected
    }

    fn close(&self, _key: &InstanceKey, _why: nessa_sandbox::application::Closing) {}

    fn hold_runs(&self, _key: &InstanceKey) -> Option<RunHold> {
        None
    }

    fn release_runs(&self, _key: &InstanceKey, _hold: RunHold) {}

    async fn snapshot(
        &self,
        _key: &InstanceKey,
        _hold: RunHold,
        _upload: Option<nessa_sandbox::application::PresignedUpload>,
    ) -> Result<
        nessa_sandbox::application::RunnerSnapshot,
        nessa_sandbox::application::ControllerError,
    > {
        Err(nessa_sandbox::application::ControllerError::NotServing)
    }
}

#[tokio::test]
async fn a_connection_its_record_no_longer_names_gets_no_credential() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    world
        .controller
        .reset(CHAT, person(), &Unheard)
        .await
        .unwrap();
    send(&mut client, mint(3, key.store.to_string(), CHAT)).await;
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::TurnToken(MintAnswer::Refused {
            reason: MintRefusal::RunNotLive,
            ..
        }))
    ));
    send(&mut client, git(3, CHAT, "github.com")).await;
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::GitCredential(GitCredentialAnswer::Refused {
            reason: GitCredentialRefusal::RunNotLive,
            ..
        }))
    ));
}

#[tokio::test]
async fn a_refreshed_allow_set_goes_out_at_a_higher_revision() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    world.hub.refresh_egress(&key).await.unwrap();
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut client).await else {
        panic!("expected an egress policy");
    };
    assert_eq!(policy.revision, 1);
    assert_eq!(policy.git_hosts, vec!["github.com"]);
}

#[tokio::test]
async fn an_allow_set_is_derived_again_only_when_what_it_reads_moved() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let client = world.adopted(&key).await;
    let connection = world.frames.1.lock().unwrap()[0];
    let quiet = |client| async move {
        let mut client = client;
        let heard = tokio::time::timeout(Duration::from_millis(200), next(&mut client))
            .await
            .ok();
        (client, heard)
    };
    world.hub.refresh_moved(&key, connection).await.unwrap();
    let (mut client, heard) = quiet(client).await;
    assert_eq!(heard, None, "unmoved hosts send no policy");
    world.hosts.moved.store(true, Ordering::SeqCst);
    world.hub.refresh_moved(&key, connection).await.unwrap();
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut client).await else {
        panic!("expected an egress policy");
    };
    assert_eq!(policy.revision, 1);
    assert_eq!(policy.git_hosts, vec!["github.com", "ghe.example"]);
    world.hub.refresh_moved(&key, connection).await.unwrap();
    let (mut client, heard) = quiet(client).await;
    assert_eq!(heard, None, "the same reading is not derived twice");
    world.hosts.forbidding.store(true, Ordering::SeqCst);
    world.hub.refresh_moved(&key, connection).await.unwrap();
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut client).await else {
        panic!("expected an egress policy after the policy alone changed");
    };
    assert_eq!(policy.revision, 2);
    assert_eq!(policy.git_hosts, vec!["ghe.example"]);
    world.hosts.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        world.hub.refresh_moved(&key, connection).await,
        Err(NotSent::PolicyUnavailable)
    );
    world.hosts.failing.store(false, Ordering::SeqCst);
    let _replacement = world.adopted(&key).await;
    assert_eq!(
        world.hub.refresh_moved(&key, connection).await,
        Err(NotSent::NotConnected),
        "a refresh for a replaced connection is not answered by its successor"
    );
}

#[tokio::test]
async fn one_sleep_at_a_time_holds_a_connections_runs() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let bound = || {
        LeaderFrame::RunBound(sandbox_runner::RunBound {
            run: "run-1".to_owned(),
            cmd_epoch: 3,
            execution_id: "execution-1".to_owned(),
        })
    };
    let hold = world.hub.hold_runs(&key).unwrap();
    assert!(
        world.hub.hold_runs(&key).is_none(),
        "one sleep holds a connection's runs at a time"
    );
    assert_eq!(world.hub.send(&key, bound()), Err(NotSent::Snapshotting));
    world.hub.release_runs(&key, hold);
    assert_eq!(world.hub.send(&key, bound()), Ok(()));
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::RunBound(_))
    ));
}

#[tokio::test]
async fn a_refresh_started_on_a_replaced_connection_is_not_sent_to_its_successor() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let _first = world.adopted(&key).await;
    world.hosts.closed.store(true, Ordering::SeqCst);
    let hub = world.hub.clone();
    let refreshing = {
        let key = key.clone();
        tokio::spawn(async move { hub.refresh_egress(&key).await })
    };
    world.hosts.entered.notified().await;
    let mut second = world.adopted(&key).await;
    world.hosts.open.notify_one();
    assert_eq!(refreshing.await.unwrap(), Err(NotSent::NotConnected));
    world.hub.refresh_egress(&key).await.unwrap();
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut second).await else {
        panic!("expected the successor's own egress policy");
    };
    assert_eq!(policy.revision, 1);
}

#[tokio::test]
async fn a_cancelled_sleep_leaves_the_connections_runs_admitted() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let controller = world.controller.clone();
    let hub = world.hub.clone();
    let sleeping =
        tokio::spawn(async move { controller.sleep(CHAT, person(), hub.as_ref()).await });
    let Some(LeaderFrame::Snapshot(_)) = next(&mut client).await else {
        panic!("expected a snapshot request");
    };
    sleeping.abort();
    assert!(sleeping.await.unwrap_err().is_cancelled());
    let bound = LeaderFrame::RunBound(sandbox_runner::RunBound {
        run: "run-1".to_owned(),
        cmd_epoch: 3,
        execution_id: "execution-1".to_owned(),
    });
    assert_eq!(world.hub.send(&key, bound), Ok(()));
}

#[tokio::test]
async fn a_stalled_renewal_does_not_stop_the_connection_answering() {
    let world = World::new(HubTiming {
        renewal: Duration::from_millis(200),
        ..HubTiming::default()
    })
    .await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    world.gate.closed.store(true, Ordering::SeqCst);
    world.gate.entered.notified().await;
    send(&mut client, mint(3, key.store.to_string(), CHAT)).await;
    assert!(matches!(
        next(&mut client).await,
        Some(LeaderFrame::TurnToken(MintAnswer::Refused { .. }))
    ));
    world.gate.closed.store(false, Ordering::SeqCst);
    world.gate.open.notify_one();
}

#[tokio::test]
async fn a_hold_keeps_runs_waiting_while_the_runner_reconnects() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let _first = world.adopted(&key).await;
    let hold = world.hub.hold_runs(&key).unwrap();
    let _second = world.adopted(&key).await;
    assert_eq!(world.hub.hold_runs(&key), None, "one hold per sandbox");
    let bound = || {
        LeaderFrame::RunBound(sandbox_runner::RunBound {
            run: "run-1".to_owned(),
            cmd_epoch: 3,
            execution_id: "execution-1".to_owned(),
        })
    };
    assert_eq!(world.hub.send(&key, bound()), Err(NotSent::Snapshotting));
    world.hub.release_runs(&key, RunHold(hold.0 + 1));
    assert_eq!(world.hub.send(&key, bound()), Err(NotSent::Snapshotting));
    world.hub.release_runs(&key, hold);
    assert_eq!(world.hub.send(&key, bound()), Ok(()));
}

#[tokio::test]
async fn a_connection_reads_no_more_requests_than_it_has_room_for() {
    let world = World::new(HubTiming {
        renewal: Duration::from_millis(200),
        in_flight: 1,
        ..HubTiming::default()
    })
    .await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    world.gate.closed.store(true, Ordering::SeqCst);
    world.gate.entered.notified().await;
    send(&mut client, mint(3, key.store.to_string(), CHAT)).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(300), next(&mut client))
            .await
            .is_err(),
        "the request waits while the one slot is taken"
    );
    world.gate.closed.store(false, Ordering::SeqCst);
    world.gate.open.notify_one();
    loop {
        match next(&mut client).await {
            Some(LeaderFrame::TurnToken(MintAnswer::Refused { .. })) => break,
            Some(LeaderFrame::Adopt(_)) => continue,
            other => panic!("expected the mint answer, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn a_runner_that_stops_reading_is_let_go_within_the_write_limit() {
    let world = World::new(HubTiming {
        write: Duration::from_millis(300),
        ..HubTiming::default()
    })
    .await;
    let key = world.woken().await;
    let _client = world.adopted(&key).await;
    let padding = "x".repeat(64 * 1024);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        if matches!(world.hub.presence(&key), Presence::AbsentFor(_)) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "a runner that reads nothing stayed connected"
        );
        for _ in 0..64 {
            let _ = world.hub.send(
                &key,
                LeaderFrame::RunBound(sandbox_runner::RunBound {
                    run: padding.clone(),
                    cmd_epoch: 3,
                    execution_id: "execution-1".to_owned(),
                }),
            );
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn run_events_are_handed_on_in_wire_order_even_when_the_runner_leaves() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let exited = |run: &str| {
        RunnerFrame::Exited(sandbox_runner::Exited {
            run: run.to_owned(),
            cmd_epoch: 3,
            cleanup: sandbox_runner::Cleanup {
                confirmed: true,
                forced: false,
            },
            workspace_changed: false,
        })
    };
    let runs = ["run-1", "run-2", "run-3", "run-4", "run-5"];
    for run in runs {
        send(&mut client, exited(run)).await;
    }
    client.close(None).await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !matches!(world.hub.presence(&key), Presence::AbsentFor(_)) {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let handed: Vec<String> = world
        .frames
        .0
        .lock()
        .unwrap()
        .iter()
        .filter_map(|frame| match frame {
            RunnerFrame::Exited(exited) => Some(exited.run.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(handed, runs);
}

#[tokio::test]
async fn a_snapshot_asked_under_a_released_hold_is_refused() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let _first = world.adopted(&key).await;
    let old = world.hub.hold_runs(&key).unwrap();
    let mut second = world.adopted(&key).await;
    world.hub.release_runs(&key, old);
    let _new = world.hub.hold_runs(&key).unwrap();
    assert_eq!(
        world.hub.snapshot(&key, old, None).await.unwrap_err(),
        nessa_sandbox::application::ControllerError::NotServing
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_millis(200), next(&mut second))
            .await
            .ok(),
        None,
        "the runner was not asked for a snapshot"
    );
}

#[tokio::test]
async fn an_adoption_derived_before_a_newer_refresh_starts_with_nothing_allowed() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let _first = world.adopted(&key).await;
    world.hosts.closed.store(true, Ordering::SeqCst);
    let mut second = world.dial(None).await.unwrap();
    send(&mut second, RunnerFrame::Hello(world.hello(&key))).await;
    world.hosts.entered.notified().await;
    world.hub.refresh_egress(&key).await.unwrap();
    world.hosts.open.notify_one();
    let Some(LeaderFrame::Adopt(adopt)) = next(&mut second).await else {
        panic!("expected adopt");
    };
    assert!(
        adopt.egress_policy.git_hosts.is_empty(),
        "the set derived before the refresh is not adopted"
    );
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut second).await else {
        panic!("expected a fresh egress policy");
    };
    assert_eq!(policy.revision, 1);
    assert_eq!(policy.git_hosts, vec!["github.com"]);
}

#[tokio::test]
async fn a_refresh_that_cannot_derive_the_set_leaves_nothing_allowed() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    world.hosts.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        world.hub.refresh_egress(&key).await,
        Err(NotSent::PolicyUnavailable)
    );
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut client).await else {
        panic!("expected an emptied egress policy");
    };
    assert_eq!(policy.revision, 1);
    assert!(policy.git_hosts.is_empty() && policy.hosts.is_empty());
    send(&mut client, git(3, CHAT, "github.com")).await;
    let Some(LeaderFrame::GitCredential(answer)) = next(&mut client).await else {
        panic!("expected the git answer");
    };
    assert!(matches!(
        answer,
        GitCredentialAnswer::Refused {
            reason: GitCredentialRefusal::HostNotConnected,
            ..
        }
    ));
}

#[tokio::test]
async fn a_refresh_with_no_connection_still_outdates_an_adoption_being_derived() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    world.hosts.closed.store(true, Ordering::SeqCst);
    let mut client = world.dial(None).await.unwrap();
    send(&mut client, RunnerFrame::Hello(world.hello(&key))).await;
    world.hosts.entered.notified().await;
    assert_eq!(
        world.hub.refresh_egress(&key).await,
        Err(NotSent::NotConnected)
    );
    world.hosts.open.notify_one();
    let Some(LeaderFrame::Adopt(adopt)) = next(&mut client).await else {
        panic!("expected adopt");
    };
    assert!(
        adopt.egress_policy.git_hosts.is_empty(),
        "the set derived before the refresh is not adopted"
    );
    let Some(LeaderFrame::EgressPolicy(policy)) = next(&mut client).await else {
        panic!("expected a fresh egress policy");
    };
    assert_eq!(policy.git_hosts, vec!["github.com"]);
}

#[tokio::test]
async fn a_runner_that_only_reads_is_closed_at_the_silence_limit_despite_a_backlog() {
    let world = World::new(HubTiming {
        silence: Duration::from_millis(200),
        keepalive: Duration::from_secs(60),
        ..HubTiming::default()
    })
    .await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let backlog = 200_000;
    for _ in 0..backlog {
        world
            .hub
            .send(&key, LeaderFrame::Keepalive(Keepalive {}))
            .unwrap();
    }
    let mut read = 0;
    loop {
        let message = tokio::time::timeout(Duration::from_secs(30), client.next())
            .await
            .expect("the hub let the runner go in time");
        match message {
            Some(Ok(Message::Text(_))) => read += 1,
            Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
            Some(Ok(_)) => {}
        }
    }
    assert!(
        read < backlog,
        "the silence limit closed the connection before the backlog drained ({read} read)"
    );
}

#[tokio::test]
async fn a_run_queued_before_a_reset_is_never_sent() {
    let world = World::new(HubTiming::default()).await;
    let key = world.woken().await;
    let mut client = world.adopted(&key).await;
    let bound = LeaderFrame::RunBound(sandbox_runner::RunBound {
        run: "run-1".to_owned(),
        cmd_epoch: 3,
        execution_id: "execution-1".to_owned(),
    });
    assert_eq!(world.hub.send(&key, bound.clone()), Ok(()));
    RunnerLink::close(
        world.hub.as_ref(),
        &key,
        nessa_sandbox::application::Closing::Reset,
    );
    assert_eq!(world.hub.send(&key, bound), Err(NotSent::NotConnected));
    match next(&mut client).await {
        Some(LeaderFrame::Refused(refused)) => {
            assert_eq!(refused.reason, RefusedReason::Superseded)
        }
        None => {}
        other => panic!("the queued run was sent after the reset: {other:?}"),
    }
}

#[path = "runs.rs"]
mod runs;
