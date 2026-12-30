use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex as StdMutex;

use async_trait::async_trait;
use nessa_agent_launch::protocol::{
    OriginKind, Payer, PayerKind, TurnAccounts, TurnFactsRecord, TurnTokenClaims,
    TURN_FACTS_VERSION,
};
use nessa_agent_launch::spec::EgressProvider;
use nessa_agent_ports::agent_execution::providers::{
    ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseGuard, ExecutableUseSnapshot,
    HereLaunch,
};
use nessa_auth_ports::domain::{AppNamespace, GroupId, OrganizationId, Owner, OwnerRef};
use nessa_deployment::{Epoch, StoreIncarnation};
use nessa_model_egress::application::{BudgetRefusal, EgressStoreError, MintError};
use nessa_sandbox::application::EgressError;
use tokio::io::AsyncReadExt;
use tokio::net::UnixStream;

use super::*;
use crate::sandbox_runner::SandboxConversation;

const CHAT: &str = "chat-1";

struct TeamChat;

#[async_trait]
impl SandboxConversations for TeamChat {
    async fn conversation(
        &self,
        conversation: &str,
    ) -> Result<Option<SandboxConversation>, EgressError> {
        Ok((conversation == CHAT).then(|| SandboxConversation {
            owner: Owner::new(
                OrganizationId::new("acme").unwrap(),
                OwnerRef::Group(GroupId::new("g_red").unwrap()),
            ),
            app_namespace: AppNamespace::DEFAULT,
            deleted: false,
        }))
    }
}

struct Running;

#[async_trait]
impl RunningTurnFacts for Running {
    async fn facts(&self, conversation: &str, execution: &str) -> Option<TurnFactsRecord> {
        (conversation == CHAT && execution.starts_with("execution-")).then(|| TurnFactsRecord {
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

impl TurnTokenMint for ClaimsAsToken {
    fn mint(&self, claims: &TurnTokenClaims) -> Result<String, MintError> {
        Ok(serde_json::to_string(claims).unwrap())
    }
}

#[derive(Default)]
struct Revoked(StdMutex<Vec<String>>);

#[async_trait]
impl TurnRevocations for Revoked {
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError> {
        self.0.lock().unwrap().push(run.turn.clone());
        Ok(())
    }

    async fn refusal(
        &self,
        _store: &StoreIncarnation,
        _conversation: &str,
        _turn: &str,
    ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
        Ok(None)
    }
}

struct Term;

impl LocalTerm for Term {
    fn term(&self) -> Option<LeaseTerm> {
        Some(LeaseTerm {
            store: StoreIncarnation::from_bytes([1; 16]),
            epoch: Epoch::new(3).unwrap(),
        })
    }
}

async fn ask(sockets: &Path) -> HelperAnswer {
    let socket = std::fs::read_dir(sockets)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let request = HelperRequest {
        v: HELPER_VERSION,
        provider: EgressProvider::Anthropic,
    };
    let mut line = serde_json::to_string(&request).unwrap();
    line.push('\n');
    stream.write_all(line.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    serde_json::from_str(answer.trim_end()).unwrap()
}

fn refused(answer: &HelperAnswer) -> Option<HelperRefusal> {
    match answer {
        HelperAnswer::Refused { refused, .. } => Some(*refused),
        HelperAnswer::Token { .. } => None,
    }
}

async fn settled(revoked: &Revoked, count: usize) -> Vec<String> {
    for _ in 0..200 {
        let seen = revoked.0.lock().unwrap().clone();
        if seen.len() >= count {
            return seen;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    revoked.0.lock().unwrap().clone()
}

#[tokio::test]
async fn spec_ttoken_009_a_local_team_turn_gets_a_token_for_its_own_turn_only() {
    let directory = tempfile::tempdir().unwrap();
    let short = tempfile::tempdir_in("/tmp").unwrap();
    let sockets = short.path().join("sockets");
    let revoked = Arc::new(Revoked::default());
    let hosts = LocalTeamHosts::new(LocalTeamParts {
        conversations: Arc::new(TeamChat),
        facts: Arc::new(Running),
        mint: Arc::new(ClaimsAsToken),
        revocations: revoked.clone(),
        term: Arc::new(Term),
        workspace: directory.path().to_path_buf(),
        model_base_url: "http://127.0.0.1:9".to_owned(),
        token_helper: directory.path().join("helper"),
        agent_homes: directory.path().join("homes"),
        sockets: sockets.clone(),
        token_ttl: Duration::from_secs(60),
        programs: crate::local_team::supervised_test::supervised(),
    });
    assert!(hosts
        .open("chat-elsewhere", "claude")
        .await
        .unwrap()
        .is_none());
    let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
    assert_eq!(
        refused(&ask(&sockets).await),
        Some(HelperRefusal::NoLiveTurn)
    );

    run.turn_starting("execution-1");
    let HelperAnswer::Token { token, .. } = ask(&sockets).await else {
        panic!("a bound turn gets a token");
    };
    let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
    assert_eq!(claims.turn, "execution-1");
    assert_eq!(claims.conversation, CHAT);
    assert_eq!(claims.deployment, LOCAL_DEPLOYMENT);
    assert_eq!(claims.workload, local_workload(LOCAL_DEPLOYMENT));
    assert_eq!(claims.run_epoch, 3);

    run.turn_starting("execution-2");
    assert_eq!(settled(&revoked, 1).await, vec!["execution-1".to_owned()]);
    let HelperAnswer::Token { token, .. } = ask(&sockets).await else {
        panic!("the next turn gets a token of its own");
    };
    let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
    assert_eq!(claims.turn, "execution-2");

    let _ = run.end(LeaseEndCause::Closed).await;
    assert_eq!(
        settled(&revoked, 2).await,
        vec!["execution-1".to_owned(), "execution-2".to_owned()]
    );
}

#[tokio::test]
async fn starting_local_team_harness_does_not_readmit_executable() {
    struct CountingUse {
        executable: PathBuf,
        admits: Arc<AtomicUsize>,
    }

    impl ExecutableUse for CountingUse {
        fn executable(&self) -> &Path {
            &self.executable
        }

        fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
            self.admits.fetch_add(1, Ordering::SeqCst);
            panic!("LocalTeamHost::start must not call admit() a second time")
        }
    }

    let directory = tempfile::tempdir().unwrap();
    let short = tempfile::tempdir_in("/tmp").unwrap();
    let hosts = LocalTeamHosts::new(LocalTeamParts {
        conversations: Arc::new(TeamChat),
        facts: Arc::new(Running),
        mint: Arc::new(ClaimsAsToken),
        revocations: Arc::new(Revoked::default()),
        term: Arc::new(Term),
        workspace: directory.path().to_path_buf(),
        model_base_url: "http://127.0.0.1:9".to_owned(),
        token_helper: directory.path().join("helper"),
        agent_homes: directory.path().join("homes"),
        sockets: short.path().join("sockets"),
        token_ttl: Duration::from_secs(60),
        programs: crate::local_team::supervised_test::supervised(),
    });
    let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
    let admits = Arc::new(AtomicUsize::new(0));

    let mut process = run
        .host()
        .start(HarnessLaunch {
            environment: BTreeMap::new(),
            here: Some(HereLaunch {
                executable: ExecutableUseSnapshot::new(
                    PathBuf::from("/bin/sh"),
                    Arc::new(CountingUse {
                        executable: PathBuf::from("/bin/sh"),
                        admits: admits.clone(),
                    }),
                )
                .unwrap(),
                arguments: vec!["-c".into(), "true".into()],
                workspace: directory.path().to_path_buf(),
                environment: BTreeMap::new(),
            }),
        })
        .expect("valid executable starts");
    assert_eq!(admits.load(Ordering::SeqCst), 0);
    process
        .control
        .cleanup(Duration::from_millis(50), Duration::from_millis(50))
        .await
        .expect("spawned process cleans up cleanly");

    let missing = directory.path().join("does-not-exist-binary");
    assert!(run
        .host()
        .start(HarnessLaunch {
            environment: BTreeMap::new(),
            here: Some(HereLaunch {
                executable: ExecutableUseSnapshot::new(
                    missing.clone(),
                    Arc::new(CountingUse {
                        executable: missing,
                        admits: admits.clone(),
                    }),
                )
                .unwrap(),
                arguments: Vec::new(),
                workspace: directory.path().to_path_buf(),
                environment: BTreeMap::new(),
            }),
        })
        .is_err());
    assert_eq!(admits.load(Ordering::SeqCst), 0);

    let _ = run.end(LeaseEndCause::Closed).await;
}

#[tokio::test]
async fn answer_refuses_while_previous_turn_revocation_is_pending() {
    struct GatedRevocations {
        release: tokio::sync::Notify,
        called: tokio::sync::Notify,
    }

    #[async_trait]
    impl TurnRevocations for GatedRevocations {
        async fn revoke(&self, _run: &RunRef) -> Result<(), EgressStoreError> {
            self.called.notify_one();
            self.release.notified().await;
            Ok(())
        }

        async fn refusal(
            &self,
            _store: &StoreIncarnation,
            _conversation: &str,
            _turn: &str,
        ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
            Ok(None)
        }
    }

    let directory = tempfile::tempdir().unwrap();
    let short = tempfile::tempdir_in("/tmp").unwrap();
    let sockets = short.path().join("sockets");
    let revocations = Arc::new(GatedRevocations {
        release: tokio::sync::Notify::new(),
        called: tokio::sync::Notify::new(),
    });
    let hosts = LocalTeamHosts::new(LocalTeamParts {
        conversations: Arc::new(TeamChat),
        facts: Arc::new(Running),
        mint: Arc::new(ClaimsAsToken),
        revocations: revocations.clone(),
        term: Arc::new(Term),
        workspace: directory.path().to_path_buf(),
        model_base_url: "http://127.0.0.1:9".to_owned(),
        token_helper: directory.path().join("helper"),
        agent_homes: directory.path().join("homes"),
        sockets: sockets.clone(),
        token_ttl: Duration::from_secs(60),
        programs: crate::local_team::supervised_test::supervised(),
    });
    let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
    run.turn_starting("execution-1");
    assert!(matches!(ask(&sockets).await, HelperAnswer::Token { .. }));

    run.turn_starting("execution-2");
    revocations.called.notified().await;
    assert_eq!(
        refused(&ask(&sockets).await),
        Some(HelperRefusal::NoLiveTurn)
    );

    revocations.release.notify_one();
    let mut got_turn_2 = false;
    for _ in 0..100 {
        if let HelperAnswer::Token { token, .. } = ask(&sockets).await {
            let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
            assert_eq!(claims.turn, "execution-2");
            got_turn_2 = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(got_turn_2);
    let _ = run.end(LeaseEndCause::Closed).await;
}

#[tokio::test]
async fn serve_helpers_rejects_mismatched_uid_and_times_out_stalled_reader() {
    use std::os::unix::fs::MetadataExt;

    let directory = tempfile::tempdir().unwrap();
    let short = tempfile::tempdir_in("/tmp").unwrap();
    let parts = Arc::new(LocalTeamParts {
        conversations: Arc::new(TeamChat),
        facts: Arc::new(Running),
        mint: Arc::new(ClaimsAsToken),
        revocations: Arc::new(Revoked::default()),
        term: Arc::new(Term),
        workspace: directory.path().to_path_buf(),
        model_base_url: "http://127.0.0.1:9".to_owned(),
        token_helper: directory.path().join("helper"),
        agent_homes: directory.path().join("homes"),
        sockets: short.path().join("sockets"),
        token_ttl: Duration::from_secs(60),
        programs: crate::local_team::supervised_test::supervised(),
    });
    let run = LocalTeamRun::open(
        parts,
        Arc::new(TermTasks::new()),
        CHAT.to_owned(),
        directory.path().to_path_buf(),
        LaunchAgent::named("claude").unwrap(),
    )
    .unwrap();
    run.turn_starting("execution-1");

    let wrong_uid_path = short.path().join("wrong-uid.sock");
    let wrong_listener = UnixListener::bind(&wrong_uid_path).unwrap();
    let own_uid = std::fs::symlink_metadata(&wrong_uid_path).unwrap().uid();
    let (stop_tx, stop_rx) = watch::channel(false);
    let wrong_task = tokio::spawn(serve_helpers_with(
        wrong_listener,
        own_uid.wrapping_add(1),
        4,
        Duration::from_millis(200),
        Arc::downgrade(&run),
        stop_rx,
    ));
    let mut client = UnixStream::connect(&wrong_uid_path).await.unwrap();
    let _ = client
        .write_all(b"{\"v\":1,\"provider\":\"anthropic\"}\n")
        .await;
    let mut reply = String::new();
    let _ = client.read_to_string(&mut reply).await;
    assert!(reply.is_empty());
    let _ = stop_tx.send(true);
    let _ = wrong_task.await;

    let timeout_path = short.path().join("timeout.sock");
    let timeout_listener = UnixListener::bind(&timeout_path).unwrap();
    let (stop_tx, stop_rx) = watch::channel(false);
    let timeout_task = tokio::spawn(serve_helpers_with(
        timeout_listener,
        own_uid,
        1,
        Duration::from_millis(50),
        Arc::downgrade(&run),
        stop_rx,
    ));
    let mut stalled = UnixStream::connect(&timeout_path).await.unwrap();
    let mut reply = String::new();
    let read = tokio::time::timeout(Duration::from_secs(2), stalled.read_to_string(&mut reply))
        .await
        .expect("stalled reader is closed by server timeout")
        .unwrap();
    assert_eq!(read, 0);
    let _ = stop_tx.send(true);
    let _ = timeout_task.await;

    let _ = run.end(LeaseEndCause::Closed).await;
}
