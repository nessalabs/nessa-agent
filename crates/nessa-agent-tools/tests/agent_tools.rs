#![cfg(unix)]
#![allow(dead_code)]

use nessa_agent_domain::agent_execution::executions::InvocationStage;
use nessa_agent_engine::agent_execution::agents::Phase;
use nessa_agent_engine::agent_execution::subagents::{
    LiveCapacity, OwnershipCoordinator, OwnershipDependencies,
};
use nessa_agent_engine::handles::Turn;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::sessions::{RuntimeMessageCommitClock, SessionStorage};
use nessa_agent_ports::agent_execution::subagents::OwnershipStore;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ChannelsWiring, ConversationAccessPolicyEvaluator, ConversationCaller,
    ConversationDependencies, ConversationError, ConversationLimits, ConversationRepository,
    ConversationService, ConversationWiring, Environments, ProviderSessionErasers,
    RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_conversation_core::ConversationId;
use nessa_conversation_stores::conversation_test_support::{
    only, AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, Provider,
    ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use nessa_conversation_stores::infrastructure::{DurableOwnershipAudit, LocalConversationStore};
use nessa_session_store::{RecordStorage, SqliteOwnershipStore};
use nessa_session_view::view::ConversationDisposition;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

fn caller_on(request: &str, surface: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: surface.into(),
        action_id: request.into(),
        person: None,
    }
}

fn caller(request: &str) -> ConversationCaller {
    caller_on(request, "panel")
}

fn id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

fn message(text: &str) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    }
}

fn image_message(media_type: &str, size: u64) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: "hello".into(),
        images: vec![nessa_conversation::application::SubmittedImage {
            digest: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .into(),
            media_type: media_type.into(),
            size,
        }],
        ..SubmittedMessage::default()
    }
}

async fn is_over(message: &Turn) -> bool {
    match message.result().await {
        Ok(_) => true,
        Err(error) => !error.owed(),
    }
}

fn fixture(
    root: &Path,
    provider: Arc<ProviderFactory>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_with_wiring(root, provider, |_| ConversationWiring::default())
}

fn fixture_with_wiring(
    root: &Path,
    provider: Arc<ProviderFactory>,
    wiring: impl FnOnce(&Arc<RecordStorage>) -> ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through_with_wiring(
        root,
        provider,
        nessa_conversation_stores::infrastructure::in_process_environment().into(),
        nessa_conversation_stores::conversation_test_support::access_policy(),
        ProviderSessionErasers::default(),
        |storage| storage,
        wiring,
    )
}

fn fixture_in(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: Environments,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_admitted_by(
        root,
        provider,
        environment,
        nessa_conversation_stores::conversation_test_support::access_policy(),
    )
}

fn fixture_admitted_by(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_with_sessions(
        root,
        provider,
        environment,
        policy,
        ProviderSessionErasers::default(),
    )
}

fn fixture_with_sessions(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through(
        root,
        provider,
        environment,
        policy,
        provider_sessions,
        |storage| storage,
    )
}

fn fixture_saving_through(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
    sessions: impl FnOnce(Arc<RecordStorage>) -> Arc<dyn SessionStorage>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through_with_wiring(
        root,
        provider,
        environment,
        policy,
        provider_sessions,
        sessions,
        |_| ConversationWiring::default(),
    )
}

fn fixture_saving_through_with_wiring(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
    sessions: impl FnOnce(Arc<RecordStorage>) -> Arc<dyn SessionStorage>,
    wiring: impl FnOnce(&Arc<RecordStorage>) -> ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    nessa_local_storage::create_directory(root).unwrap();
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(
                nessa_conversation_stores::conversation_test_support::access_policy(),
            ),
    );
    let wiring = wiring(&storage);
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: only(Arc::new(Provider::new(provider))),
            storage: sessions(storage.clone()),
            metadata: metadata.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions,
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment,
        },
        ConversationLimits::default(),
        None,
        wiring,
    )
    .unwrap();
    (service, storage, metadata)
}

async fn retire(
    service: ConversationService,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
) {
    service.shutdown().await.unwrap();
    drop(service);
    storage.shutdown().await.unwrap();
    drop(storage);
    drop(metadata);
}

async fn opened(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
) {
    service
        .create(
            target.clone(),
            caller("create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if provider.open_calls.load(Ordering::SeqCst) >= 1 {
                let agent = service
                    .test_resolve_agent(target, &caller("create"))
                    .await
                    .unwrap();
                if agent.state().phase() == Phase::Ready {
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn finish_turn(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
) {
    send(service, target, execution, "finished").await;
    let turn =
        nessa_agent_domain::agent_execution::executions::ExecutionId::new(execution).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let started = provider
                .executions
                .lock()
                .unwrap()
                .iter()
                .any(|id| id == execution);
            if started {
                let agent = service
                    .test_resolve_agent(target, &caller("create"))
                    .await
                    .unwrap();
                let settled = agent
                    .session()
                    .snapshot()
                    .await
                    .and_then(|snapshot| {
                        snapshot
                            .invocations
                            .into_iter()
                            .find(|record| record.request.execution_id == turn)
                    })
                    .is_some_and(|record| {
                        matches!(
                            record.scheduling.last().map(|event| event.stage),
                            Some(InvocationStage::Settled | InvocationStage::Cancelled)
                        )
                    });
                if settled {
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the turn's scheduling did not settle");
}

async fn send(service: &ConversationService, target: &ConversationId, execution: &str, text: &str) {
    send_as(service, target, caller(execution), text).await;
}

async fn send_as(
    service: &ConversationService,
    target: &ConversationId,
    caller: ConversationCaller,
    text: &str,
) {
    let execution = caller.action_id.clone();
    service
        .submit(
            target.clone(),
            caller,
            execution,
            message(text),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
}

const TURN_HOLD_HANG: Duration = Duration::from_secs(60);

async fn hold_turn(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
) -> oneshot::Sender<()> {
    hold_turn_on(service, provider, target, execution, "panel").await
}

async fn hold_turn_on(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
    surface: &str,
) -> oneshot::Sender<()> {
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let started = provider.execution_started.notified();
    let pending = {
        let service = service.clone();
        let target = target.clone();
        let caller = caller_on(execution, surface);
        tokio::spawn(async move { send_as(&service, &target, caller, "active").await })
    };
    if tokio::time::timeout(TURN_HOLD_HANG, started).await.is_err() {
        panic!(
            "held turn had not started after {TURN_HOLD_HANG:?}; submit finished={} executions={:?}",
            pending.is_finished(),
            provider.executions.lock().unwrap()
        );
    }
    match tokio::time::timeout(TURN_HOLD_HANG, pending).await {
        Ok(joined) => joined.expect("held turn submit panicked"),
        Err(_) => panic!(
            "held turn submit had not finished after {TURN_HOLD_HANG:?}; executions={:?}",
            provider.executions.lock().unwrap()
        ),
    }
    release
}

mod parent_stop {
    use super::*;

    pub fn wiring(root: &Path, cascade: bool) -> nessa_conversation::application::OwnershipWiring {
        let root = root.to_path_buf();
        nessa_conversation::application::OwnershipWiring::new(
            move |factory| {
                OwnershipCoordinator::new(OwnershipDependencies {
                    store: Arc::new(
                        SqliteOwnershipStore::open(&root.join("ownership.sqlite3")).unwrap(),
                    ),
                    audit: Arc::new(
                        DurableOwnershipAudit::new(
                            root.join("ownership-audit"),
                            Arc::new(TestClock),
                        )
                        .unwrap(),
                    ),
                    factory,
                    room: Arc::new(LiveCapacity::new(32)),
                })
            },
            cascade,
            None,
        )
    }

    pub async fn recover(service: &ConversationService, root: &Path) {
        service.resume_owned_threads().await.unwrap();
        let restored = SqliteOwnershipStore::open(&root.join("ownership.sqlite3")).unwrap();
        let snapshot = OwnershipStore::read(&restored).await.unwrap();
        service.recover_owned_threads(&snapshot).await.unwrap();
    }
}

#[path = "conversation/agent_tools.rs"]
mod agent_tool_tests;

#[tokio::test]
async fn conversation_tools_serves_sep_2640_skills_through_relay() {
    use nessa_acp::sessions::StandInGrants;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_domain::mcp_skills::EXTENSION;
    use nessa_agent_ports::clock::RuntimeClock;
    use nessa_agent_tools::conversation_tools::ConversationTools;
    use nessa_conversation_local::mcp_servers::infrastructure::{
        built_in_digest, read_line, write_line, Answer, ConversationGrants, Hello, OsTokens, Relay,
    };
    use nessa_mcp_client::McpServers;
    use nessa_mcp_servers::application::BuiltInServer;
    use nessa_mcp_servers::domain::ConfigurationKey;
    use serde_json::{json, Value};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let served_server: Arc<dyn BuiltInServer> =
        ConversationTools::new(Arc::new(nessa_types::agents::AgentRegistry::compiled()));
    let key = ConfigurationKey::new([7; 32]);
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new("session-agents").unwrap());
    let token = grant.environment()[0].1.clone();
    let relay = Arc::new(
        Relay::new(Arc::new(servers), grants.clone(), key.clone())
            .with_built_in(served_server.clone()),
    );
    let digest = built_in_digest(&key, served_server.as_ref());
    let (client, server) = tokio::io::duplex(1 << 20);
    let served = tokio::spawn(async move { relay.serve(server).await });
    let (from, mut to) = tokio::io::split(client);
    let mut from = BufReader::new(from);
    let hello = Hello {
        server: served_server.name().to_owned(),
        configuration: digest,
        session: token,
    };
    write_line(&mut to, &hello).await.unwrap();
    assert_eq!(
        read_line::<Answer>(&mut from).await.unwrap(),
        Answer::Accepted
    );

    async fn ask(
        to: &mut tokio::io::WriteHalf<tokio::io::DuplexStream>,
        from: &mut BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
        request: Value,
    ) -> Value {
        let mut line = serde_json::to_string(&request).unwrap();
        line.push('\n');
        to.write_all(line.as_bytes()).await.unwrap();
        to.flush().await.unwrap();
        let mut reply = String::new();
        from.read_line(&mut reply).await.unwrap();
        serde_json::from_str::<Value>(&reply).unwrap()
    }

    let init = ask(
        &mut to,
        &mut from,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2026-07-28"}}),
    )
    .await;
    assert_eq!(init["result"]["protocolVersion"], "2026-07-28");
    assert_eq!(
        init["result"]["capabilities"]["extensions"][EXTENSION]["directoryRead"],
        json!(true)
    );

    let listed = ask(
        &mut to,
        &mut from,
        json!({"jsonrpc": "2.0", "id": 2, "method": "skills/list", "params": {}}),
    )
    .await;
    assert_eq!(
        listed["result"]["skills"][0]["uri"],
        "skill://nessa-agents/SKILL.md"
    );

    let read_ref = ask(
        &mut to,
        &mut from,
        json!({"jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": {"uri": "skill://nessa-agents/references/workflows.md"}}),
    )
    .await;
    assert!(read_ref["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("arrange_window"));

    let missing = ask(
        &mut to,
        &mut from,
        json!({"jsonrpc": "2.0", "id": 4, "method": "skills/get", "params": {"uri": "skill://nope/SKILL.md"}}),
    )
    .await;
    assert_eq!(missing["error"]["code"], -32602);

    to.shutdown().await.unwrap();
    drop(from);
    tokio::time::timeout(Duration::from_secs(5), served)
        .await
        .expect("served to its end")
        .unwrap();
    let _ = grant;
}
