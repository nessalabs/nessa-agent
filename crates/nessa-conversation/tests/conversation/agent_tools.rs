//! Source-bound admission shares the real mutation-command fixture and provider.
use super::super::super::super::{
    sending::thread_report_admission::source_chain_is_unstopped, AgentEnd, LeaseEndCause,
    McpAppInitiator, StopBy,
};
use super::*;
use crate::application::{
    AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, ConversationFuture, ReportRegistration,
    ThreadReport, ThreadReportStore, ThreadTurn,
};
use crate::infrastructure::LocalThreadReports;
#[cfg(unix)]
use crate::mcp_servers::conversation_tools::ConversationTools;
#[cfg(unix)]
use crate::mcp_servers::{
    domain::ConfigurationKey,
    infrastructure::{
        built_in_digest, read_line, write_line, Answer, ConversationGrants, Hello, OsTokens, Relay,
    },
};
#[cfg(unix)]
use nessa_acp::sessions::StandInGrants;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, ExecutionOutcome, Initiation};
#[cfg(unix)]
use nessa_agent_domain::agent_execution::{
    executions::{Initiator, MessageChunk},
    prompts::{MessageSender, NoteAuthor},
    sessions::SessionId,
    tools::{McpTool, ToolCallId, ToolCallUpdate, ToolStatus},
};
use nessa_agent_engine::agent_execution::agents::Resumed;
use nessa_agent_ports::agent_execution::{
    agents::resumed_turn_id,
    commands::{
        CreationFuture, CreationReceipt, CreationStorage, CreationStorageError,
        CreationStorageLease, MutationReceipt,
    },
    executions::ExecutionUpdate,
    providers,
    sessions::StorageError,
};
#[cfg(unix)]
use nessa_agent_ports::{
    agent_execution::executions::SubmissionMode as InvocationSubmissionMode, clock::RuntimeClock,
};
use nessa_auth::domain::PrincipalId;
#[cfg(unix)]
use nessa_mcp_client::McpServers;
use nessa_types::app_rights::PluginRight;
#[cfg(unix)]
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize},
    Mutex,
};
#[cfg(unix)]
use tokio::io::{AsyncBufReadExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<AgentToolAuditRecord>>,
    fail: bool,
}
impl AgentToolAudit for Audit {
    fn record(&self, record: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        self.records.lock().unwrap().push(record);
        Box::pin(async move {
            if self.fail {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

#[tokio::test]
async fn source_admission_preserves_the_running_owner_actor_and_target() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    let target = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let (_, stop) = tokio::sync::watch::channel(false);
    let admitted = service
        .admit_agent_tool(
            source.clone(),
            "tool-call".into(),
            "send_message".into(),
            Some(target.clone()),
            AgentToolRequest {
                logical: "logical-request".into(),
                command: "stable-request".into(),
            },
            stop,
        )
        .await
        .unwrap();
    assert_eq!(
        admitted.caller().principal_id,
        caller("expected").principal_id
    );
    assert_eq!(admitted.caller().surface_id, "panel");
    assert_eq!(admitted.caller().action_id, "stable-request");
    {
        let records = audit.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].source, source);
        assert_eq!(records[0].target, Some(target));
        assert_eq!(records[0].execution, "source-turn");
        assert_eq!(records[0].request, "logical-request");
        assert_eq!(records[0].command, "stable-request");
        assert!(records[0].allowed);
        assert_eq!(records[0].policies, ["owner.agent_tools"]);
    }
    drop(release);
    retire(service, storage, metadata).await;
}

struct Holds(Mutex<Vec<PluginRight>>);
impl crate::application::AppHoldings for Holds {
    fn holds<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Vec<PluginRight>> {
        assert_eq!(app.as_str(), "app:lab");
        let held = self.0.lock().unwrap().clone();
        Box::pin(async move { Ok(held) })
    }
}

#[tokio::test]
async fn spec_plugrec_006_agent_writes_for_its_app_until_records_are_off() {
    let (service, provider, metadata, _storage) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let holdings = Arc::new(Holds(Mutex::new(vec![PluginRight::RecordsChange])));
    service.bind_app_holdings(holdings.clone());
    let write = |call: &str| {
        let (_, stop) = tokio::sync::watch::channel(false);
        service.admit_agent_tool(
            source.clone(),
            call.into(),
            crate::application::WRITE_RECORD_TOOL.into(),
            None,
            AgentToolRequest {
                logical: call.into(),
                command: call.into(),
            },
            stop,
        )
    };
    assert!(matches!(
        write("other-chat").await,
        Err(ConversationError::NotFound)
    ));
    let app = PrincipalId::new("app:lab").unwrap();
    {
        let mut records = metadata.records.lock().unwrap();
        let record = records.remove(&source).unwrap();
        records.insert(
            source.clone(),
            record.in_project_made_for(Some(app.clone())),
        );
    }
    let admitted = write("made-for").await.unwrap();
    assert_eq!(admitted.made_for(), Some(&app));
    assert_eq!(admitted.conversation(), &source);
    *holdings.0.lock().unwrap() = vec![PluginRight::RecordsRead];
    assert!(matches!(
        write("read-only").await,
        Err(ConversationError::NotFound)
    ));
    holdings.0.lock().unwrap().clear();
    assert!(matches!(
        write("turned-off").await,
        Err(ConversationError::NotFound)
    ));
    let answers: Vec<_> = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .map(|record| (record.call.clone(), record.allowed))
        .collect();
    assert_eq!(
        answers,
        [
            ("other-chat".to_owned(), false),
            ("made-for".to_owned(), true),
            ("read-only".to_owned(), false),
            ("turned-off".to_owned(), false),
        ]
    );
    drop(release);
}

#[derive(Clone, Copy, Debug)]
enum SourceChange {
    Unchanged,
    Fenced,
    Cancelled,
    MetadataFailure,
}

/// The initial metadata reply is stale while live() waits; a real deletion
/// fence commits without stopping the retained Agent or changing its snapshot.
#[tokio::test]
async fn source_admission_reloads_metadata_after_waiting_for_live_evidence() {
    for change in [
        SourceChange::Unchanged,
        SourceChange::Fenced,
        SourceChange::Cancelled,
        SourceChange::MetadataFailure,
    ] {
        let (service, provider, metadata, _storage) =
            crate::conversation_test_support::fixture(ConversationLimits::default());
        let source = id();
        let target = id();
        opened(&service, &provider, &source).await;
        let release_turn = hold_turn(&service, &provider, &source, "source-turn").await;
        let live = service.resolve(&source, &caller("capture")).await.unwrap();
        let snapshot = live.agent.session_manager().snapshot().await.unwrap();
        let lease = snapshot
            .lease
            .as_ref()
            .unwrap()
            .held()
            .unwrap()
            .id()
            .as_str()
            .to_owned();
        let opens = provider.open_calls.load(Ordering::SeqCst);
        let audit = Arc::new(Audit::default());
        service.bind_agent_tool_audit(audit.clone());
        let (entered, initial_read) = oneshot::channel();
        let (release, initial_release) = oneshot::channel();
        *metadata.metadata_load_gate.lock().unwrap() = Some((entered, initial_release));
        let (stop, stopped) = tokio::sync::watch::channel(false);
        let pending = {
            let service = service.clone();
            let source = source.clone();
            let target = target.clone();
            tokio::spawn(async move {
                let admitted = service
                    .admit_agent_tool(
                        source,
                        "delivery-call".into(),
                        "create_thread".into(),
                        Some(target.clone()),
                        AgentToolRequest {
                            logical: "raw-logical".into(),
                            command: "scoped-command".into(),
                        },
                        stopped,
                    )
                    .await?;
                service
                    .create(target, admitted.caller(), RequestedConversation::default())
                    .await
            })
        };
        initial_read.await.unwrap();
        // The captured initial reply cannot become source authority merely
        // because live() was delayed behind an unrelated map holder.
        let map = service.inner.conversations.lock().await;
        release.send(()).unwrap();
        let fence = match change {
            SourceChange::Fenced => {
                let fence = service
                    .fence(
                        &source,
                        &caller("delete-source"),
                        nessa_artifacts::application::ChatArtifacts::Keep,
                    )
                    .await
                    .unwrap();
                assert!(metadata
                    .records
                    .lock()
                    .unwrap()
                    .get(&source)
                    .unwrap()
                    .deletion()
                    .is_some());
                assert_eq!(
                    live.agent.active_execution_id().unwrap().as_str(),
                    "source-turn"
                );
                Some(fence)
            }
            SourceChange::Cancelled => {
                stop.send_replace(true);
                None
            }
            SourceChange::MetadataFailure => {
                *metadata.metadata_load_failure.lock().unwrap() = Some(ConversationError::Metadata);
                None
            }
            SourceChange::Unchanged => None,
        };
        drop(map);
        let result = tokio::time::timeout(TURN_HOLD_HANG, pending)
            .await
            .unwrap()
            .unwrap();
        match change {
            SourceChange::Unchanged => assert!(result.is_ok(), "{result:?}"),
            SourceChange::Fenced => assert!(
                matches!(&result, Err(ConversationError::NotFound)),
                "{result:?}"
            ),
            SourceChange::Cancelled => {
                assert!(
                    matches!(&result, Err(ConversationError::Unavailable)),
                    "{result:?}"
                )
            }
            SourceChange::MetadataFailure => {
                assert!(
                    matches!(&result, Err(ConversationError::Metadata)),
                    "{result:?}"
                )
            }
        }
        let created = metadata.records.lock().unwrap().contains_key(&target);
        assert_eq!(
            created,
            matches!(change, SourceChange::Unchanged),
            "{change:?}"
        );
        if !created {
            assert_eq!(
                provider.open_calls.load(Ordering::SeqCst),
                opens,
                "no target provider dispatch: {change:?}"
            );
        }
        {
            let records = audit.records.lock().unwrap();
            if matches!(change, SourceChange::MetadataFailure) {
                assert!(
                    records.is_empty(),
                    "an unreadable source cannot invent a policy decision"
                );
            } else {
                assert_eq!(records.len(), 1);
                let record = &records[0];
                assert_eq!(record.source, source);
                assert_eq!(record.target, Some(target));
                assert_eq!(record.execution, "source-turn");
                assert_eq!(record.lease, lease);
                assert_eq!(record.call, "delivery-call");
                assert_eq!(record.request, "raw-logical");
                assert_eq!(record.command, "scoped-command");
                assert_eq!(record.tool, "create_thread");
                assert_eq!(record.principal, "person");
                assert_eq!(record.surface, "panel");
                assert!(record.owner_initiated);
                assert_eq!(record.allowed, !matches!(change, SourceChange::Fenced));
                if record.allowed {
                    assert_eq!(record.policies, ["owner.agent_tools"]);
                    assert_eq!(record.reason, None);
                } else {
                    assert!(record.policies.is_empty());
                    assert_eq!(record.reason.as_deref(), Some("not_permitted"));
                }
            }
        }
        drop(fence);
        drop(release_turn);
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn source_without_a_running_turn_and_a_cancelled_call_admit_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    for cancelled in [false, true] {
        let (_, stop) = tokio::sync::watch::channel(cancelled);
        assert!(service
            .admit_agent_tool(
                source.clone(),
                "call".into(),
                "create_thread".into(),
                None,
                AgentToolRequest {
                    logical: "request".into(),
                    command: "command".into()
                },
                stop
            )
            .await
            .is_err());
    }
    assert!(audit.records.lock().unwrap().is_empty());
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn admission_audit_failure_is_visible_before_a_target_command_can_be_called() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    service.bind_agent_tool_audit(Arc::new(Audit {
        fail: true,
        ..Default::default()
    }));
    let (_, stop) = tokio::sync::watch::channel(false);
    assert!(matches!(
        service
            .admit_agent_tool(
                source,
                "call".into(),
                "create_thread".into(),
                Some(id()),
                AgentToolRequest {
                    logical: "request".into(),
                    command: "command".into()
                },
                stop
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    drop(release);
    retire(service, storage, metadata).await;
}

#[cfg(unix)]
struct McpClient {
    input: BufReader<ReadHalf<DuplexStream>>,
    output: WriteHalf<DuplexStream>,
    next: u64,
}
#[cfg(unix)]
impl McpClient {
    async fn connect(
        relay: Arc<Relay>,
        digest: String,
        token: String,
    ) -> (Self, tokio::task::JoinHandle<()>) {
        let (client, server) = tokio::io::duplex(1 << 20);
        let serving = tokio::spawn(async move { relay.serve(server).await });
        let (input, mut output) = tokio::io::split(client);
        let mut input = BufReader::new(input);
        write_line(
            &mut output,
            &Hello {
                server: "nessa-agents".into(),
                configuration: digest,
                session: token,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            read_line::<Answer>(&mut input).await.unwrap(),
            Answer::Accepted
        );
        (
            Self {
                input,
                output,
                next: 0,
            },
            serving,
        )
    }
    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.next += 1;
        write_line(&mut self.output, &json!({"jsonrpc":"2.0","id":self.next,"method":"tools/call","params":{"name":tool,"arguments":arguments}})).await.unwrap();
        let answer = tokio::time::timeout(Duration::from_secs(30), async {
            // An answer is not a hello: `read_line` takes at most a hello's
            // bytes, and a page of events is longer than that.
            let mut line = Vec::new();
            self.input.read_until(b'\n', &mut line).await.unwrap();
            serde_json::from_slice::<Value>(&line).unwrap()
        })
        .await
        .unwrap();
        assert_eq!(answer["id"], self.next);
        answer["result"].clone()
    }
}

#[cfg(unix)]
#[tokio::test]
async fn create_thread_sends_its_first_message_once_at_an_access_within_the_caller() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let first_turns = |worker: String| {
        let service = service.clone();
        async move {
            let live = service
                .resolve(
                    &ConversationId::new(&worker).unwrap(),
                    &caller("first-turns"),
                )
                .await
                .unwrap();
            let snapshot = live.agent.session_manager().snapshot().await.unwrap();
            snapshot
                .invocations
                .iter()
                .map(|record| {
                    (
                        record.request.execution_id.as_str().to_owned(),
                        record.request.user_message.text_str().to_owned(),
                    )
                })
                .collect::<Vec<_>>()
        }
    };

    let audited = audit.records.lock().unwrap().len();
    let empty = client
        .call("create_thread", json!({"requestId":"first","message":""}))
        .await;
    assert!(
        empty["structuredContent"]["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("invalid_request")),
        "{empty}"
    );
    assert_eq!(audit.records.lock().unwrap().len(), audited);

    let above = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"first work","access":"full"}),
        )
        .await;
    assert!(
        above["structuredContent"]["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("access_above_caller")),
        "{above}"
    );
    let refusal = audit.records.lock().unwrap().last().cloned().unwrap();
    assert!(!refusal.allowed);
    assert_eq!(refusal.tool, "create_thread");
    assert_eq!(refusal.reason.as_deref(), Some("access_above_caller"));

    let elsewhere = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"first work","where":"new"}),
        )
        .await;
    let told = elsewhere["structuredContent"]["error"].as_str();
    assert!(
        told.is_some_and(|told| told.starts_with("place_refused")
            && told.contains("needs access auto or full")
            && told.ends_with("nothing was made")),
        "{elsewhere}"
    );
    let refusal = audit.records.lock().unwrap().last().cloned().unwrap();
    assert!(!refusal.allowed);
    assert_eq!(refusal.reason.as_deref(), Some("place_refused"));
    assert_eq!(refusal.policies, ["thread.start_elsewhere"]);

    let made = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"first work","access":"ask","where":"here"}),
        )
        .await;
    assert_eq!(made["isError"], false, "{made}");
    assert_eq!(made["structuredContent"]["where"], Value::Null);
    let worker = made["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    let execution = made["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        first_turns(worker.clone()).await,
        vec![(execution.clone(), "first work".to_owned())],
        "the refused call made nothing and the first message is the thread's one turn"
    );
    assert_eq!(
        super::super::load_conversation(
            service.inner.metadata.as_ref(),
            &ConversationId::new(&worker).unwrap()
        )
        .await
        .unwrap()
        .unwrap()
        .approval_mode(),
        nessa_session_view::domain::ConversationApprovalMode::Ask
    );

    let identity = service
        .whoami(&source, &caller("parent-identity"))
        .await
        .unwrap();
    assert!(identity.ownership_known);
    assert_eq!(identity.subagents[0].session_id, worker);
    let child = service
        .whoami(
            &ConversationId::new(&worker).unwrap(),
            &caller("child-identity"),
        )
        .await
        .unwrap();
    assert_eq!(child.delegated_by, Some(source.to_string()));
    assert_eq!(child.root_session_id, worker);
    assert!(child.parent_session_id.is_none());
    let mut shared = caller("shared-identity");
    shared.person = Some(PrincipalId::new("guest").unwrap());
    let parent_view = service.whoami(&source, &shared).await.unwrap();
    assert!(parent_view.subagents.is_empty());
    let child_view = service
        .whoami(&ConversationId::new(&worker).unwrap(), &shared)
        .await
        .unwrap();
    assert!(child_view.delegated_by.is_none());
    let retried = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"first work","access":"ask"}),
        )
        .await;
    assert_eq!(retried["structuredContent"]["threadId"], worker.as_str());
    assert_eq!(
        retried["structuredContent"]["executionId"],
        execution.as_str()
    );
    assert_eq!(first_turns(worker.clone()).await.len(), 1);

    let changed = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"other work","access":"ask"}),
        )
        .await;
    assert!(
        changed["structuredContent"]["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("request_conflict")
                && error.contains("was used for another first message")
                && error.contains(&format!("on record as executionId {execution}"))),
        "{changed}"
    );
    assert_eq!(first_turns(worker.clone()).await.len(), 1);

    drop(release);
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    let live_source = service.resolve(&source, &caller("idle")).await.unwrap();
    tokio::time::timeout(TURN_HOLD_HANG, async {
        loop {
            let snapshot = live_source
                .agent
                .session_manager()
                .snapshot()
                .await
                .unwrap();
            if snapshot
                .invocations
                .iter()
                .all(|record| record.result.is_some())
                && live_source.agent.active_execution_id().is_none()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the source is idle once the first message's report ran");
    let release = hold_turn(&service, &provider, &source, "source-next-turn").await;
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while live_source
            .agent
            .active_execution_id()
            .is_none_or(|running| running.as_str() != "source-next-turn")
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the next turn runs");
    let later = client
        .call(
            "create_thread",
            json!({"requestId":"first","message":"first work","access":"ask"}),
        )
        .await;
    let later = later["structuredContent"]["error"]
        .as_str()
        .unwrap_or_default();
    assert!(
        later.starts_with("request_conflict")
            && later.contains(&worker)
            && later.contains(&format!("on record as executionId {execution}")),
        "a retry from a later turn names the thread and its first message: {later}"
    );
    assert_eq!(first_turns(worker.clone()).await.len(), 1);

    drop(release);
    drop(client);
    serving.await.unwrap();
    retire(service, storage, metadata).await;
}

/// The model-facing path carries only a source grant, then uses actual service
/// command coordinators and committed reads. A fast worker emits a tool event.
#[cfg(unix)]
#[tokio::test]
async fn agent_tools_relay_create_send_replay_and_refuse_a_foreign_target() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) = McpClient::connect(
        relay.clone(),
        digest.clone(),
        grant.environment()[0].1.clone(),
    )
    .await;
    let before_unknown_agent = audit.records.lock().unwrap().len();
    let unknown_agent = client
        .call(
            "create_thread",
            json!({"requestId":"unknown-agent","agent":"not-an-agent","message":"first work"}),
        )
        .await;
    assert_eq!(
        unknown_agent["structuredContent"]["error"], "invalid_request",
        "{unknown_agent}"
    );
    assert_eq!(audit.records.lock().unwrap().len(), before_unknown_agent);
    let created = client
        .call(
            "create_thread",
            json!({"requestId":"worker-create","message":"first work"}),
        )
        .await;
    assert_eq!(created["isError"], false, "{created}");
    let worker = created["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while provider.executions.lock().unwrap().len() < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the worker's first turn started");
    let before_passive = provider.executions.lock().unwrap().clone();
    let passive = client.call("send_message",json!({"threadId":worker,"message":"context only","mode":"passive","requestId":"worker-note"})).await;
    assert_eq!(passive["isError"], false, "{passive}");
    assert_eq!(passive["structuredContent"]["deliveryState"], "recorded");
    assert!(passive["structuredContent"].get("executionId").is_none());
    let passive_retry = client.call("send_message",json!({"threadId":worker,"message":"context only","mode":"passive","requestId":"worker-note"})).await;
    assert_eq!(
        passive_retry["structuredContent"]["messageId"],
        passive["structuredContent"]["messageId"]
    );
    let changed_passive = client.call("send_message",json!({"threadId":worker,"message":"different context","mode":"passive","requestId":"worker-note"})).await;
    assert_eq!(
        changed_passive["structuredContent"]["error"],
        "idempotency_conflict"
    );
    assert_eq!(
        *provider.executions.lock().unwrap(),
        before_passive,
        "passive delivery starts no model turn"
    );
    provider
        .execution_updates
        .lock()
        .unwrap()
        .push(ExecutionUpdate::Tool(
            ToolCallUpdate::new(
                ToolCallId::new("worker-tool").unwrap(),
                None,
                None,
                Some(ToolStatus::Completed),
                None,
                None,
            )
            .with_mcp_tool(McpTool::new("worker-mcp", "echo").unwrap()),
        ));
    let sent = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","requestId":"worker-send"}),
        )
        .await;
    assert_eq!(sent["isError"], false, "{sent}");
    let execution = sent["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let worker_id = ConversationId::new(&worker).unwrap();
    let worker_live = service
        .resolve(&worker_id, &caller("author-check"))
        .await
        .unwrap();
    let worker_snapshot = worker_live
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap();
    let note = worker_snapshot
        .notes
        .iter()
        .find(|note| note.text.as_str() == "context only")
        .unwrap();
    assert!(matches!(&note.author, Initiator::Agent(origin)
        if origin.conversation() == source.to_string() && origin.execution().as_str() == "source-turn"));
    assert!(matches!(
        note.context().unwrap().author(),
        NoteAuthor::Agent
    ));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let submission = service
                .current_submission(worker_id.clone(), caller("check"), execution.clone())
                .await
                .unwrap();
            if matches!(submission.disposition, ConversationDisposition::Settled) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let worker_snapshot = worker_live
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap();
    let sent_record = worker_snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)
        .unwrap();
    assert!(
        matches!(sent_record.initiation.initiator(), Initiator::Agent(origin)
        if origin.conversation() == source.to_string() && origin.execution().as_str() == "source-turn")
    );
    assert!(
        matches!(sent_record.request.user_message.sender(), MessageSender::Agent(origin)
        if origin.conversation() == source.to_string() && origin.execution().as_str() == "source-turn")
    );
    let mut after: Option<String> = None;
    let mut kinds = Vec::new();
    let mut observed_tool = false;
    loop {
        let args = match &after {
            None => json!({"threadId":worker,"replay":true}),
            Some(cursor) => json!({"threadId":worker,"after":cursor}),
        };
        let batch = client.call("subscribe", args).await;
        assert_eq!(batch["isError"], false, "{batch}");
        let batch = &batch["structuredContent"];
        for event in batch["events"].as_array().unwrap() {
            kinds.push(event["kind"].as_str().unwrap().to_owned());
            if event["toolId"] == "worker-tool" {
                observed_tool = true;
                assert_eq!(event["name"], "echo");
            }
        }
        after = Some(batch["cursor"].as_str().unwrap().into());
        if batch["more"] == false {
            break;
        }
    }
    assert!(kinds.iter().any(|kind| kind == "turn.accepted"));
    assert!(kinds.iter().any(|kind| kind == "turn.started"));
    assert!(kinds.iter().any(|kind| kind == "turn.ended"));
    assert!(observed_tool);
    let duplicate = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","requestId":"worker-send"}),
        )
        .await;
    assert_eq!(duplicate["structuredContent"]["executionId"], execution);
    assert_eq!(
        provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .filter(|turn| **turn == execution)
            .count(),
        1
    );
    let changed_active_mode = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","mode":"steering","requestId":"worker-send"}),
        )
        .await;
    assert_eq!(
        changed_active_mode["structuredContent"]["error"],
        "request_conflict"
    );
    let stopped = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"executionId":execution,"requestId":"worker-stop"}),
        )
        .await;
    assert_eq!(stopped["isError"], false, "{stopped}");
    assert_eq!(
        stopped["structuredContent"]["command"]["outcome"],
        "alreadyFinal"
    );
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    let no_active = client.call("stop_thread", json!({"threadId":worker})).await;
    assert_eq!(no_active["structuredContent"]["error"], "no_active_turn");
    for replay in [true, false] {
        let invalid_replay = client
            .call(
                "subscribe",
                json!({"threadId":worker,"after":after,"replay":replay}),
            )
            .await;
        assert_eq!(
            invalid_replay["structuredContent"]["error"], "invalid_request",
            "after and replay:{replay} are mutually exclusive: {invalid_replay}"
        );
    }
    let invalid_wait = client
        .call("subscribe", json!({"threadId":worker,"waitMs":30001}))
        .await;
    assert_eq!(
        invalid_wait["structuredContent"]["error"],
        "invalid_request"
    );
    // Hold a real worker execution, steer through the provider's existing
    // non-native fallback, then stop the captured running parent through MCP.
    let (release_active, active_gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(active_gate);
    let active = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"stay active","requestId":"worker-active"}),
        )
        .await;
    assert_eq!(active["isError"], false, "{active}");
    let active_execution = active["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !provider
            .executions
            .lock()
            .unwrap()
            .contains(&active_execution)
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    assert!(matches!(
        service
            .admit_agent_tool(
                worker_id.clone(),
                "agent-tool-call".into(),
                "create_thread".into(),
                Some(id()),
                AgentToolRequest {
                    logical: "agent-attempt".into(),
                    command: "agent-attempt".into()
                },
                stopped,
            )
            .await,
        Err(ConversationError::NotFound)
    ));
    drop(stop);
    let denied = audit.records.lock().unwrap().last().unwrap().clone();
    assert_eq!(denied.execution, active_execution);
    assert!(!denied.owner_initiated && !denied.allowed);
    for tool in [
        "read_artifact",
        "edit_artifact",
        "list_artifact_comments",
        "reply_to_artifact_comment",
    ] {
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        service
            .admit_agent_tool(
                worker_id.clone(),
                format!("{tool}-call"),
                tool.into(),
                None,
                AgentToolRequest {
                    logical: format!("agent-attempt-{tool}"),
                    command: format!("agent-attempt-{tool}"),
                },
                stopped,
            )
            .await
            .unwrap_or_else(|error| panic!("{tool} in a turn the owner did not start: {error:?}"));
        let admitted = audit.records.lock().unwrap().last().unwrap().clone();
        assert!(!admitted.owner_initiated && admitted.allowed, "{tool}");
    }
    let before_null_stop = audit.records.lock().unwrap().len();
    let before_null_cancel = provider.cancel_calls.load(Ordering::SeqCst);
    let null_stop = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"executionId":null,"requestId":"null-stop"}),
        )
        .await;
    assert_eq!(
        null_stop["structuredContent"]["error"], "invalid_request",
        "{null_stop}"
    );
    assert_eq!(audit.records.lock().unwrap().len(), before_null_stop);
    assert_eq!(
        provider.cancel_calls.load(Ordering::SeqCst),
        before_null_cancel
    );
    assert_eq!(
        service
            .active_execution(worker_id.clone(), caller("null-stop-check"))
            .await
            .unwrap(),
        Some(active_execution.clone())
    );
    let steering = client.call("send_message",json!({"threadId":worker,"message":"adjust direction","mode":"steering","requestId":"worker-steer"})).await;
    assert_eq!(steering["isError"], false, "{steering}");
    let steering_execution = steering["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let live = service
        .resolve(&worker_id, &caller("verify-steer"))
        .await
        .unwrap();
    let snapshot = live.agent.session_manager().snapshot().await.unwrap();
    let recorded_steer = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == steering_execution)
        .unwrap();
    assert_eq!(
        recorded_steer.submission,
        InvocationSubmissionMode::BoundarySteering
    );
    assert!(
        live.agent
            .queued_ids()
            .await
            .iter()
            .any(|queued| queued.as_str() == steering_execution),
        "the provider's non-native steer fallback stays queued behind its running parent"
    );
    let steer_retry = client.call("send_message",json!({"threadId":worker,"message":"adjust direction","mode":"steering","requestId":"worker-steer"})).await;
    assert_eq!(
        steer_retry["structuredContent"]["executionId"],
        steering_execution
    );
    let changed_steer = client.call("send_message",json!({"threadId":worker,"message":"adjust direction","mode":"queued","requestId":"worker-steer"})).await;
    assert_eq!(
        changed_steer["structuredContent"]["error"],
        "request_conflict"
    );
    let active_stop = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"requestId":"stop-active"}),
        )
        .await;
    assert_eq!(active_stop["isError"], false, "{active_stop}");
    assert_eq!(
        active_stop["structuredContent"]["executionId"],
        active_execution
    );
    assert_eq!(
        active_stop["structuredContent"]["command"]["outcome"],
        "cancelled"
    );
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        provider.cancel_turns.lock().unwrap().as_slice(),
        std::slice::from_ref(&active_execution)
    );
    let retry_stop = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"executionId":active_execution,"requestId":"stop-active"}),
        )
        .await;
    assert_eq!(
        retry_stop["structuredContent"]["command"]["outcome"],
        "cancelled"
    );
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 1);
    drop(release_active);
    // The fallback steer is ordinary queued work. Let it settle before reusing
    // this fixture's shared provider gate for a different source conversation.
    let steering_turn = ExecutionId::new(steering_execution).unwrap();
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while super::super::turn_is_final(&live, &steering_turn).await != Some(true) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("queued steering settles before another source uses the provider gate");
    // The sends above report back into the source. Let those land, so the
    // refusal below meets no other command of the same person.
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while service.inner.sending.thread_reports.waiting() > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("reports of the earlier sends were queued");
    let foreign = id();
    let mut stranger = caller("foreign-create");
    stranger.principal_id = PrincipalId::new("stranger").unwrap();
    service
        .create(foreign.clone(), stranger, RequestedConversation::default())
        .await
        .unwrap();
    let refused = client
        .call(
            "send_message",
            json!({"threadId":foreign.to_string(),"message":"unauthorized"}),
        )
        .await;
    assert_eq!(refused["isError"], true);
    assert_eq!(
        refused["structuredContent"]["error"],
        "conversation_not_found"
    );
    // The same explicit logical request stays scoped to each tool command.
    let same_request_create = client
        .call(
            "create_thread",
            json!({"requestId":"worker-send","message":"first work"}),
        )
        .await;
    assert_eq!(
        same_request_create["isError"], false,
        "{same_request_create}"
    );
    let same_request_stop = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"executionId":execution,"requestId":"worker-send"}),
        )
        .await;
    assert_eq!(same_request_stop["isError"], false, "{same_request_stop}");
    let same_request_note = client.call("send_message", json!({"threadId":worker,"message":"separate note operation","mode":"passive","requestId":"worker-send"})).await;
    assert_eq!(same_request_note["isError"], false, "{same_request_note}");
    {
        let records = audit.records.lock().unwrap();
        assert!(records
            .iter()
            .filter(|record| !record.request.starts_with("agent-attempt"))
            .all(|record| record.source == source && record.execution == "source-turn"));
        for (request, tool) in [
            ("worker-create", "create_thread"),
            ("worker-send", "send_message"),
            ("worker-stop", "stop_thread"),
            ("worker-note", "send_message"),
            ("worker-steer", "send_message"),
        ] {
            let matching: Vec<_> = records
                .iter()
                .filter(|record| record.request == request && record.tool == tool)
                .collect();
            assert!(
                !matching.is_empty(),
                "missing raw request {request} for {tool}"
            );
            assert!(matching
                .iter()
                .all(|record| record.command == matching[0].command));
            assert!(uuid::Uuid::parse_str(&matching[0].command).is_ok());
        }
        let command = |tool| {
            records
                .iter()
                .find(|record| record.request == "worker-send" && record.tool == tool)
                .unwrap()
                .command
                .clone()
        };
        assert_ne!(command("create_thread"), command("send_message"));
        assert_ne!(command("stop_thread"), command("send_message"));
        assert_ne!(command("create_thread"), command("stop_thread"));
    }
    // A second live source uses the same Relay and raw request, but owns a
    // different command and created target. No model-facing source argument exists.
    let other_source = id();
    opened(&service, &provider, &other_source).await;
    let release_other = hold_turn(&service, &provider, &other_source, "other-source-turn").await;
    let other_live = service
        .resolve(&other_source, &caller("other-read"))
        .await
        .unwrap();
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while other_live
            .agent
            .active_execution_id()
            .as_ref()
            .map(ExecutionId::as_str)
            != Some("other-source-turn")
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the second source is authoritatively active before its Relay call");
    let other_grant = grants.grant(&SessionId::new(other_source.to_string()).unwrap());
    let (mut other_client, other_serving) =
        McpClient::connect(relay, digest, other_grant.environment()[0].1.clone()).await;
    let other_created = other_client
        .call(
            "create_thread",
            json!({"requestId":"worker-create","message":"first work"}),
        )
        .await;
    assert_eq!(other_created["isError"], false, "{other_created}");
    assert_ne!(
        other_created["structuredContent"]["threadId"],
        created["structuredContent"]["threadId"]
    );
    {
        let records = audit.records.lock().unwrap();
        let original = records
            .iter()
            .find(|record| record.source == source && record.request == "worker-create")
            .unwrap();
        let other = records
            .iter()
            .find(|record| record.source == other_source && record.request == "worker-create")
            .unwrap();
        assert_ne!(original.command, other.command);
        assert_eq!(other.execution, "other-source-turn");
    }
    drop(other_client);
    drop(other_grant);
    other_serving.await.unwrap();
    drop(release_other);
    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    retire(service, storage, metadata).await;
}

struct HeldAudit {
    entered: tokio::sync::Notify,
    release: Mutex<Option<oneshot::Receiver<()>>>,
    recorded: AtomicBool,
}
impl AgentToolAudit for HeldAudit {
    fn record(&self, _: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        let release = self.release.lock().unwrap().take().unwrap();
        self.entered.notify_one();
        Box::pin(async move {
            release.await.map_err(|_| ConversationError::Audit)?;
            self.recorded.store(true, Ordering::SeqCst);
            Ok(())
        })
    }
}

#[tokio::test]
async fn admitted_agent_tool_audit_finishes_after_its_response_caller_is_lost() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    let release_turn = hold_turn(&service, &provider, &source, "source-turn").await;
    let (release, wait) = oneshot::channel();
    let audit = Arc::new(HeldAudit {
        entered: tokio::sync::Notify::new(),
        release: Mutex::new(Some(wait)),
        recorded: false.into(),
    });
    service.bind_agent_tool_audit(audit.clone());
    let entered = audit.entered.notified();
    let pending = {
        let service = service.clone();
        tokio::spawn(async move {
            let (_sender, stop) = tokio::sync::watch::channel(false);
            service
                .admit_agent_tool(
                    source,
                    "call".into(),
                    "create_thread".into(),
                    Some(id()),
                    AgentToolRequest {
                        logical: "request".into(),
                        command: "command".into(),
                    },
                    stop,
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(10), entered)
        .await
        .unwrap();
    pending.abort();
    let _ = pending.await;
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !audit.recorded.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    drop(release_turn);
    retire(service, storage, metadata).await;
}

/// The source's saved turns whose message is a thread report, once there are
/// `count` of them and no report waits.
#[cfg(unix)]
async fn reports_in(
    service: &ConversationService,
    source: &ConversationId,
    count: usize,
) -> Vec<String> {
    reports_after(service, source, 0, count).await
}

#[cfg(unix)]
async fn reports_after(
    service: &ConversationService,
    source: &ConversationId,
    skip: usize,
    count: usize,
) -> Vec<String> {
    let count = skip + count;
    let reports = reports_until(service, source, count).await;
    reports[skip..].to_vec()
}

#[cfg(unix)]
async fn reports_until(
    service: &ConversationService,
    source: &ConversationId,
    count: usize,
) -> Vec<String> {
    tokio::time::timeout(TURN_HOLD_HANG, async {
        loop {
            let live = service.resolve(source, &caller("reports")).await.unwrap();
            let snapshot = live.agent.session_manager().snapshot().await.unwrap();
            let reports: Vec<_> = snapshot
                .invocations
                .iter()
                .map(|record| record.request.user_message.text_str().to_owned())
                .filter(|text| text.starts_with("[Thread report]"))
                .collect();
            if reports.len() >= count && service.inner.sending.thread_reports.waiting() == 0 {
                return reports;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the reports were queued into the source")
}

/// A turn an agent sends to another thread reports back when it ends: its
/// outcome and final reply are queued into the sender as a new turn, once,
/// however often the send is retried; a steering send reports as well.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_turn_reports_its_outcome_and_reply_back_to_the_sender() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    provider.native_steering.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    service.bind_agent_tool_audit(Arc::new(Audit::default()));
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let created = client
        .call(
            "create_thread",
            json!({"requestId":"report-create","message":"first work"}),
        )
        .await;
    assert_eq!(created["isError"], false, "{created}");
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    let worker = created["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    let worker_id = ConversationId::new(&worker).unwrap();
    provider.execution_updates.lock().unwrap().extend([
        ExecutionUpdate::Message(MessageChunk::thought("weighing it")),
        ExecutionUpdate::Message(MessageChunk::text("Let me look that up.")),
        ExecutionUpdate::Tool(ToolCallUpdate::new(
            ToolCallId::new("lookup").unwrap(),
            None,
            None,
            Some(ToolStatus::Completed),
            None,
            None,
        )),
        ExecutionUpdate::Message(MessageChunk::text("The answer ")),
        ExecutionUpdate::Message(MessageChunk::text("is 42.")),
    ]);
    let sent = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","requestId":"report-send"}),
        )
        .await;
    assert_eq!(sent["isError"], false, "{sent}");
    assert_eq!(sent["structuredContent"]["reportsBack"], true);
    let execution = sent["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let reports = reports_after(&service, &source, 1, 1).await;
    assert_eq!(reports.len(), 1, "{reports:?}");
    let parent = service
        .resolve(&source, &caller("report-author"))
        .await
        .unwrap();
    let parent_snapshot = parent.agent.session_manager().snapshot().await.unwrap();
    let report_turn = parent_snapshot
        .invocations
        .iter()
        .find(|record| record.request.user_message.text_str() == reports[0])
        .unwrap();
    assert!(
        matches!(report_turn.initiation.initiator(), Initiator::Agent(origin)
        if origin.conversation() == worker && origin.execution().as_str() == execution)
    );
    assert!(
        matches!(report_turn.request.user_message.sender(), MessageSender::Agent(origin)
        if origin.conversation() == worker && origin.execution().as_str() == execution)
    );
    assert!(reports[0].contains(&worker), "{}", reports[0]);
    assert!(reports[0].contains(&execution), "{}", reports[0]);
    assert!(reports[0].contains(": completed."), "{}", reports[0]);
    assert!(
        reports[0].contains("Its reply:\nThe answer is 42."),
        "the final visible answer is carried: {}",
        reports[0]
    );
    assert!(
        !reports[0].contains("Let me look") && !reports[0].contains("weighing"),
        "text before the last tool step and thinking stay out: {}",
        reports[0]
    );
    // A retry of the finished send answers from the same report.
    let retried = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","requestId":"report-send"}),
        )
        .await;
    assert_eq!(retried["structuredContent"]["executionId"], execution);
    assert_eq!(reports_after(&service, &source, 1, 1).await.len(), 1);
    // A refused retry of the same request leaves nothing waiting.
    let conflict = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"changed","requestId":"report-send"}),
        )
        .await;
    assert_eq!(conflict["structuredContent"]["error"], "request_conflict");
    assert_eq!(reports_after(&service, &source, 1, 1).await.len(), 1);

    // An agent's steer cannot enter a person-initiated running turn, even
    // when the provider supports native steering. It runs as its own turn
    // and reports its own outcome and reply.
    provider.inject_steers.store(true, Ordering::SeqCst);
    let release_worker = hold_turn(&service, &provider, &worker_id, "worker-active").await;
    send(&service, &worker_id, "worker-queued", "after").await;
    let steered = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"also this","mode":"steering","requestId":"report-steer"}),
        )
        .await;
    assert_eq!(steered["isError"], false, "{steered}");
    assert_eq!(steered["structuredContent"]["reportsBack"], true);
    let steer = steered["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(service.inner.sending.thread_reports.waiting(), 1);
    drop(release_worker);
    let reports = reports_after(&service, &source, 1, 2).await;
    assert_eq!(reports.len(), 2, "{reports:?}");
    assert!(reports[1].contains(&steer), "{}", reports[1]);
    assert!(reports[1].contains(": completed."), "{}", reports[1]);
    assert!(
        reports[1].contains("Its reply:\nResponse: also this"),
        "the agent's own turn supplies the reply: {}",
        reports[1]
    );
    let worker_turns = service
        .resolve(&worker_id, &caller("reports"))
        .await
        .unwrap()
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap();
    let steer_record = worker_turns
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == steer)
        .unwrap();
    assert!(steer_record
        .scheduling
        .iter()
        .all(|event| event.stage != InvocationStage::Injected));
    assert_eq!(
        steer_record.scheduling.last().map(|event| event.stage),
        Some(InvocationStage::Settled)
    );
    // The queued turn after it runs and adds no second report.
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while !provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|execution| execution == "worker-queued")
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the queued turn ran");
    assert_eq!(reports_after(&service, &source, 1, 2).await.len(), 2);

    // Runner failure leaves queued work owed. Its report must wait for the
    // host's exact Stop decision instead of reporting a premature cancellation.
    *provider.execution_reply.lock().unwrap() = Some(providers::ProviderExecutionReply::Finished(
        providers::ExecutionReport::new(
            Some(Err(AgentError::Unsupported("worker failed".into()))),
            None,
            providers::ProviderSessionState::Usable,
        ),
    ));
    *provider.execution_observation_failure.lock().unwrap() =
        Some(providers::ObservationFailure::new(
            AgentError::Unsupported("worker failed".into()),
            providers::ObservationFailureCause::ExecutionFailed,
        ));
    let release_failing = hold_turn(&service, &provider, &worker_id, "worker-fails").await;
    let dropped = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"after the failure","requestId":"report-dropped"}),
        )
        .await;
    assert_eq!(dropped["isError"], false, "{dropped}");
    let dropped = dropped["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    drop(release_failing);
    let live_worker = service
        .resolve(&worker_id, &caller("inspect-owed"))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !live_worker
            .agent
            .owed_turns()
            .await
            .iter()
            .any(|turn| turn.execution_id().as_str() == dropped)
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the runner-dropped request remains owed");
    let report_source = service
        .resolve(&source, &caller("inspect-pending-report"))
        .await
        .unwrap();
    let pending_history = report_source
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap();
    assert_eq!(
        pending_history
            .invocations
            .iter()
            .filter(|record| record
                .request
                .user_message
                .text_str()
                .starts_with("[Thread report]"))
            .count(),
        3
    );
    assert_eq!(
        service.inner.sending.thread_reports.waiting(),
        1,
        "the owed request has not been reported as cancelled"
    );
    let declined = client
        .call(
            "stop_thread",
            json!({
                "threadId":worker,"executionId":dropped,"requestId":"report-decline-owed"
            }),
        )
        .await;
    assert_eq!(declined["isError"], false, "{declined}");
    assert!(
        !live_worker
            .agent
            .owed_turns()
            .await
            .iter()
            .any(|turn| turn.execution_id().as_str() == dropped),
        "{declined}"
    );
    let reports = reports_after(&service, &source, 1, 3).await;
    assert_eq!(reports.len(), 3, "{reports:?}");
    assert!(reports[2].contains(&dropped), "{}", reports[2]);
    assert!(reports[2].contains(": cancelled."), "{}", reports[2]);
    assert!(
        reports[2].contains("It gave no reply text."),
        "{}",
        reports[2]
    );

    // A queued turn withdrawn while the turn ahead still runs reports as
    // cancelled, though no invocation ends.
    let release_ahead = hold_turn(&service, &provider, &worker_id, "worker-ahead").await;
    let withdrawn = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"withdraw me","requestId":"report-withdrawn"}),
        )
        .await;
    assert_eq!(withdrawn["isError"], false, "{withdrawn}");
    let withdrawn = withdrawn["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let stopped = client
        .call(
            "stop_thread",
            json!({"threadId":worker,"executionId":withdrawn,"requestId":"report-withdraw"}),
        )
        .await;
    assert_eq!(stopped["isError"], false, "{stopped}");
    let reports = reports_after(&service, &source, 1, 4).await;
    assert_eq!(reports.len(), 4, "{reports:?}");
    assert!(reports[3].contains(&withdrawn), "{}", reports[3]);
    assert!(reports[3].contains(": cancelled."), "{}", reports[3]);
    drop(release_ahead);

    // The same request id sent to another thread is refused before anything
    // is sent or waits, so two threads never share one report.
    let other = client
        .call(
            "create_thread",
            json!({"requestId":"report-create-other","message":"first work"}),
        )
        .await;
    assert_eq!(other["isError"], false, "{other}");
    let other = other["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    let elsewhere = client
        .call(
            "send_message",
            json!({"threadId":other,"message":"work","requestId":"report-send"}),
        )
        .await;
    assert_eq!(elsewhere["structuredContent"]["error"], "request_conflict");
    assert_eq!(reports_in(&service, &source, 6).await.len(), 6);

    // A thread cannot report to itself.
    assert_eq!(
        service
            .report_thread_turn(
                source.clone(),
                "own".into(),
                ThreadReport {
                    parent: source.clone(),
                    caller: caller("own"),
                    execution: "own-report".into(),
                },
            )
            .await,
        ReportRegistration::Refused
    );
    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    retire(service, storage, metadata).await;
}

/// One subscribe call naming the sent turn waits for it and returns its
/// reply, and the turn's report is then not sent; a turn that already ended
/// answers at once. Read as events, pages of message text are read past, never
/// answered as an empty page, and the ended turn carries its reply.
#[cfg(unix)]
#[tokio::test]
async fn one_subscribe_naming_the_sent_turn_returns_its_reply_in_place_of_the_report() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    service.bind_agent_tool_audit(Arc::new(Audit::default()));
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let created = client
        .call(
            "create_thread",
            json!({"requestId":"await-create","message":"first work"}),
        )
        .await;
    assert_eq!(created["isError"], false, "{created}");
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    let worker = created["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    // Many more streamed chunks than one read takes, none of them an event.
    let mut updates: Vec<ExecutionUpdate> = (0..60)
        .map(|index| ExecutionUpdate::Message(MessageChunk::text(format!("chunk {index} "))))
        .collect();
    updates.push(ExecutionUpdate::Tool(ToolCallUpdate::new(
        ToolCallId::new("lookup").unwrap(),
        None,
        None,
        Some(ToolStatus::Completed),
        None,
        None,
    )));
    updates.push(ExecutionUpdate::Message(MessageChunk::text("Hello back.")));
    provider.execution_updates.lock().unwrap().extend(updates);
    let (finish, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let sent = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"say hi","requestId":"await-send"}),
        )
        .await;
    assert_eq!(sent["isError"], false, "{sent}");
    let execution = sent["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    // The provider's own text follows the last chunk; the chunks before
    // the tool step are not the answer.
    let said = |turn: &Value| {
        turn["reply"]
            .as_str()
            .is_some_and(|reply| reply.starts_with("Hello back.") && !reply.contains("chunk"))
    };
    // The call starts while the turn is held, and returns once it ends.
    let (waited, ()) = tokio::join!(
        client.call(
            "subscribe",
            json!({"threadId":worker,"executionId":execution}),
        ),
        async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = finish.send(());
        }
    );
    assert_eq!(waited["isError"], false, "{waited}");
    let turn = &waited["structuredContent"]["turn"];
    assert_eq!(turn["executionId"], execution.as_str(), "{waited}");
    assert_eq!(turn["finished"], true, "{waited}");
    assert_eq!(turn["outcome"], "completed", "{waited}");
    assert!(said(turn), "{waited}");
    assert_eq!(waited["structuredContent"]["timedOut"], false, "{waited}");
    // The reply reached the sender in its turn: no report follows.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(reports_after(&service, &source, 1, 0).await.is_empty());

    // Asked again after it ended, the same call answers at once.
    let started = std::time::Instant::now();
    let again = client
        .call(
            "subscribe",
            json!({"threadId":worker,"executionId":execution}),
        )
        .await;
    assert!(said(&again["structuredContent"]["turn"]), "{again}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );

    // Read as events from the start: no empty page says more is waiting, and
    // the ended turn comes with its reply.
    let mut after: Option<String> = None;
    let mut ended = None;
    for _ in 0..20 {
        let args = match &after {
            None => json!({"threadId":worker,"replay":true}),
            Some(cursor) => json!({"threadId":worker,"after":cursor}),
        };
        let batch = client.call("subscribe", args).await;
        assert_eq!(batch["isError"], false, "{batch}");
        let batch = &batch["structuredContent"];
        let events = batch["events"].as_array().unwrap();
        assert!(
            !(events.is_empty() && batch["more"] == true),
            "an empty page while more waits: {batch}"
        );
        if events.iter().any(|event| event["kind"] == "turn.ended") {
            ended = Some(batch["turn"].clone());
        }
        after = Some(batch["cursor"].as_str().unwrap().into());
        if batch["more"] == false {
            break;
        }
    }
    let ended = ended.expect("the turn's end was read");
    assert!(said(&ended), "{ended}");
    assert_eq!(ended["outcome"], "completed", "{ended}");

    // A call that gives up before the turn ends leaves the report to come.
    let (finish, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    provider
        .execution_updates
        .lock()
        .unwrap()
        .push(ExecutionUpdate::Message(MessageChunk::text("Later.")));
    let later = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"later","requestId":"await-later"}),
        )
        .await;
    let later_execution = later["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let short = client
        .call(
            "subscribe",
            json!({"threadId":worker,"executionId":later_execution,"waitMs":200}),
        )
        .await;
    assert_eq!(short["structuredContent"]["timedOut"], true, "{short}");
    assert_eq!(
        short["structuredContent"]["turn"]["finished"], false,
        "{short}"
    );
    let _ = finish.send(());
    let reports = reports_after(&service, &source, 1, 1).await;
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("Its reply:\nLater."), "{}", reports[0]);
    // Named after its report was already queued, the call still answers;
    // the report stays, so the reply comes twice, never not at all.
    let late = client
        .call(
            "subscribe",
            json!({"threadId":worker,"executionId":later_execution}),
        )
        .await;
    assert_eq!(
        late["structuredContent"]["turn"]["finished"], true,
        "{late}"
    );
    assert_eq!(reports_after(&service, &source, 1, 1).await.len(), 1);

    // Reading the thread's events past a turn's end leaves its report to
    // come: only a call naming the turn takes the reply in its place.
    provider
        .execution_updates
        .lock()
        .unwrap()
        .push(ExecutionUpdate::Message(MessageChunk::text("Streamed.")));
    let streamed = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"streamed","requestId":"await-streamed"}),
        )
        .await;
    let streamed_execution = streamed["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut after: Option<String> = None;
    let mut seen_end = false;
    for _ in 0..40 {
        let args = match &after {
            None => json!({"threadId":worker,"replay":true,"waitMs":2000}),
            Some(cursor) => json!({"threadId":worker,"after":cursor,"waitMs":2000}),
        };
        let batch = client.call("subscribe", args).await;
        let batch = &batch["structuredContent"];
        if batch["turn"]["executionId"] == streamed_execution.as_str() {
            assert!(
                batch["turn"]["reply"]
                    .as_str()
                    .unwrap()
                    .starts_with("Streamed."),
                "{batch}"
            );
            seen_end = true;
            break;
        }
        after = Some(batch["cursor"].as_str().unwrap().into());
    }
    assert!(seen_end, "the streamed turn's end was read");
    let reports = reports_after(&service, &source, 1, 2).await;
    assert!(
        reports[1].contains("Its reply:\nStreamed."),
        "{}",
        reports[1]
    );

    // executionId and replay do not go together.
    let both = client
        .call(
            "subscribe",
            json!({"threadId":worker,"executionId":execution,"replay":true}),
        )
        .await;
    assert_eq!(both["structuredContent"]["error"], "invalid_request");

    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    retire(service, storage, metadata).await;
}

/// Send `text` to `target` as the person and wait until its turn settles.
#[cfg(unix)]
async fn settled_send(
    service: &ConversationService,
    target: &ConversationId,
    execution: &str,
    text: &str,
) {
    send(service, target, execution, text).await;
    let turn =
        nessa_agent_domain::agent_execution::executions::ExecutionId::new(execution).unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let live = service.resolve(target, &caller("create")).await.unwrap();
            let settled = live
                .agent
                .session_manager()
                .snapshot()
                .await
                .is_some_and(|snapshot| {
                    snapshot.invocations.into_iter().any(|record| {
                        record.request.execution_id == turn
                            && matches!(
                                record.scheduling.last().map(|event| event.stage),
                                Some(InvocationStage::Settled | InvocationStage::Cancelled)
                            )
                    })
                });
            if settled {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the earlier turn did not settle");
}

/// A thread a person's turn asked an agent to message can follow that
/// message back to the person's own words, and the thread that created it can
/// close it. A thread it did not create it cannot.
#[cfg(unix)]
#[tokio::test]
async fn a_relayed_message_reads_back_to_the_person_and_its_creator_closes_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    // Only an agent that can resume its session is ever closed.
    provider.session_resume.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    service.bind_agent_tool_audit(Arc::new(Audit::default()));
    let source = id();
    opened(&service, &provider, &source).await;
    let stranger = id();
    opened(&service, &provider, &stranger).await;
    // What the person said before the turn that asks for the relay.
    for (execution, text) in [("first-turn", "first ask"), ("second-turn", "second ask")] {
        settled_send(&service, &source, execution, text).await;
    }
    // Those turns' starts left the provider's start signal set; take it, so
    // the held turn below is waited for, not one of theirs.
    let _ = tokio::time::timeout(Duration::ZERO, provider.execution_started.notified()).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let created = client
        .call(
            "create_thread",
            json!({"requestId":"origin-create","message":"first work"}),
        )
        .await;
    assert_eq!(created["isError"], false, "{created}");
    let worker = created["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();
    let sent = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"close yourself","requestId":"origin-send"}),
        )
        .await;
    assert_eq!(sent["isError"], false, "{sent}");
    let execution = sent["structuredContent"]["executionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let waited = client
        .call(
            "subscribe",
            json!({"threadId":worker,"executionId":execution}),
        )
        .await;
    assert_eq!(
        waited["structuredContent"]["turn"]["finished"], true,
        "{waited}"
    );

    // The worker's turn came from the source's turn, which the person typed.
    let read = client
        .call(
            "read_turn",
            json!({"threadId":worker,"executionId":execution}),
        )
        .await;
    assert_eq!(read["isError"], false, "{read}");
    let chain = &read["structuredContent"];
    assert_eq!(chain["ended"], "start", "{read}");
    assert_eq!(chain["startedBy"], "person", "{read}");
    let turns = chain["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 2, "{read}");
    assert_eq!(turns[0]["origin"], "agent");
    assert_eq!(turns[0]["said"], "close yourself");
    assert_eq!(turns[0]["from"]["threadId"], source.to_string());
    assert_eq!(turns[0]["from"]["executionId"], "source-turn");
    assert_eq!(turns[1]["origin"], "person");
    assert_eq!(turns[1]["threadId"], source.to_string());
    assert_eq!(turns[1]["said"], "active");
    // No credential registry is bound here, so the device is not known.
    assert_eq!(turns[1]["device"], "unknown");

    // Asked for, the person's earlier messages in the source thread come
    // too, oldest first; without asking, none do.
    assert!(chain.get("earlier").is_none(), "{read}");
    let wider = client
        .call(
            "read_turn",
            json!({"threadId":worker,"executionId":execution,"earlier":3}),
        )
        .await;
    let earlier = wider["structuredContent"]["earlier"].as_array().unwrap();
    assert_eq!(
        earlier
            .iter()
            .map(|turn| turn["said"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["first ask", "second ask"],
        "{wider}"
    );
    assert!(
        earlier.iter().all(|turn| turn["origin"] == "person"),
        "{wider}"
    );
    let too_many = client
        .call(
            "read_turn",
            json!({"threadId":worker,"executionId":execution,"earlier":4}),
        )
        .await;
    assert_eq!(too_many["isError"], true, "{too_many}");

    // A turn that is not saved is not found, and says nothing else.
    let missing = client
        .call(
            "read_turn",
            json!({"threadId":worker,"executionId":"no-such-turn"}),
        )
        .await;
    assert_eq!(missing["isError"], true, "{missing}");

    // Only the thread this one created can be closed by it.
    let refused = client
        .call("close_thread", json!({"threadId":stranger.to_string()}))
        .await;
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(
        refused["structuredContent"]["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("not_your_thread")),
        "{refused}"
    );
    let closed = client
        .call("close_thread", json!({"threadId":worker}))
        .await;
    assert_eq!(closed["isError"], false, "{closed}");
    assert_eq!(closed["structuredContent"]["threadId"], worker.as_str());
    assert_eq!(closed["structuredContent"]["closing"], true);
    let worker = ConversationId::new(worker.as_str()).unwrap();
    assert!(
        metadata.thread_closed(&worker).await.unwrap(),
        "the mark was not saved"
    );
    assert!(!metadata.thread_closed(&stranger).await.unwrap());
    assert!(!metadata.thread_closed(&source).await.unwrap());

    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    retire(service, storage, metadata).await;
}

/// An agent asks its owner a question: it is admitted and audited under its
/// own action, the list row carries it until the person writes in the
/// conversation, and a later ask replaces it, out of the archive. A device
/// the chat is shared with does not see it. A message refused on its way,
/// or an external event sent for the person, answers nothing. An ask past its bounds is
/// refused with what to fix, before it is admitted or audited.
#[cfg(unix)]
#[tokio::test]
async fn an_ask_waits_on_the_list_until_the_person_writes() {
    use crate::application::EVENT_SURFACE_PREFIX;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let _ = tokio::time::timeout(Duration::ZERO, provider.execution_started.notified()).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let asking = |question: &str| {
        json!({
            "question": question,
            "choices": [
                {"label": "Ship", "consequence": "The fix goes out today."},
                {"label": "Wait", "consequence": "It waits for Monday's tests."},
            ],
            "recommended": 0,
            "reason": "Every check passed.",
        })
    };
    let listed_id = source.to_string();
    let row = |service: ConversationService| {
        let listed_id = listed_id.clone();
        async move {
            let listed = service.list(caller("list"), false).await.unwrap();
            listed
                .conversations
                .into_iter()
                .find(|row| row.conversation_id == listed_id)
                .unwrap()
                .ask
        }
    };

    // Too long is refused with what to fix, and nothing is admitted.
    let too_long = client.call("ask_owner", asking(&"word ".repeat(30))).await;
    assert_eq!(too_long["isError"], true, "{too_long}");
    assert_eq!(
        too_long["structuredContent"]["error"],
        "ask_question_too_long"
    );
    assert!(audit.records.lock().unwrap().is_empty());
    assert_eq!(row(service.clone()).await, None);

    let asked = client
        .call("ask_owner", asking("Ship the Safari fix today?"))
        .await;
    assert_eq!(asked["isError"], false, "{asked}");
    let first = asked["structuredContent"]["askId"]
        .as_str()
        .unwrap()
        .to_owned();
    {
        let records = audit.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tool, "ask_owner");
        assert!(records[0].allowed);
        assert_eq!(records[0].policies, ["owner.ask_owner"]);
    }
    let kept = row(service.clone()).await.expect("the row carries the ask");
    assert_eq!(kept.ask_id, first);
    assert_eq!(kept.question, "Ship the Safari fix today?");
    assert_eq!(kept.choices.len(), 2);
    assert_eq!(kept.recommended, 0);
    assert!(kept.asked_at_ms > 0);

    // A later ask replaces it, and brings an archived chat back to the list
    // the owner reads, dated when it was asked, so it is never out of sight.
    assert!(service
        .archive(source.clone(), caller("archive"), true)
        .await
        .unwrap());
    let again = client
        .call("ask_owner", asking("Ship it after lunch?"))
        .await;
    assert_eq!(again["isError"], false, "{again}");
    let replaced = row(service.clone()).await.unwrap();
    assert_ne!(replaced.ask_id, first);
    assert_eq!(replaced.question, "Ship it after lunch?");
    let listed = service.list(caller("list"), false).await.unwrap();
    let lifted = listed
        .conversations
        .iter()
        .find(|row| row.conversation_id == listed_id)
        .unwrap();
    assert!(!lifted.archived);
    assert!(lifted.updated_at_ms >= replaced.asked_at_ms);

    // A device the chat is shared with lists the chat, not the question:
    // an agent asks its owner.
    crate::conversation_test_support::grant_as(
        metadata.as_ref(),
        &source,
        "receiver",
        crate::domain::ShareAccess::new(crate::domain::Capabilities::read(), None).unwrap(),
    )
    .await;
    let (shared, _) = service
        .list_for(
            caller("shared-list"),
            false,
            &crate::application::Reader::PairedDevice {
                receiver_id: "receiver".into(),
            },
            &caller("shared-list").principal_id,
            Some(crate::conversation_test_support::access_policy_ref()),
        )
        .await
        .unwrap();
    let seen = shared
        .conversations
        .iter()
        .find(|row| row.conversation_id == listed_id)
        .expect("the shared chat is listed");
    assert_eq!(seen.ask, None);

    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    // A message refused on its way never reached the agent, so it answered
    // nothing: the question still waits.
    assert!(service
        .submit(
            source.clone(),
            caller("refused-turn"),
            "refused-turn".into(),
            image_message("image/png", 16),
            SubmissionMode::Queue,
        )
        .await
        .is_err());
    assert_eq!(row(service.clone()).await.unwrap().ask_id, replaced.ask_id);
    // An external event the gateway sends for the person is not their
    // answer either.
    service
        .submit(
            source.clone(),
            caller_on("event-turn", &format!("{EVENT_SURFACE_PREFIX}hook")),
            "event-turn".into(),
            message("A push landed."),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(row(service.clone()).await.unwrap().ask_id, replaced.ask_id);
    // The person's next message is the answer: the ask is gone.
    settled_send(&service, &source, "answer-turn", "Ship").await;
    assert_eq!(row(service.clone()).await, None);
    // Both asks are the chat's decisions, newest first: the second answered
    // by that message, naming its choice, and the first replaced by it.
    {
        use nessa_session_view::view::OwnerDecisionOutcome;
        let decisions = service
            .decisions(source.clone(), caller("decisions"))
            .await
            .unwrap()
            .decisions;
        assert_eq!(decisions.len(), 2);
        assert_eq!(decisions[0].ask.ask_id, replaced.ask_id);
        assert!(matches!(
            &decisions[0].outcome,
            Some(OwnerDecisionOutcome::Decided { text, choice: Some(0), .. }) if text == "Ship"
        ));
        assert_eq!(decisions[1].ask.ask_id, first);
        assert!(matches!(
            &decisions[1].outcome,
            Some(OwnerDecisionOutcome::Replaced { by, .. }) if *by == replaced.ask_id
        ));
        // They are the owner's alone.
        assert!(service
            .decisions(
                source.clone(),
                ConversationCaller {
                    principal_id: PrincipalId::new("someone-else").unwrap(),
                    ..caller("decisions")
                },
            )
            .await
            .is_err());
    }
    retire(service, storage, metadata).await;
}

/// Write `ask` as the one waiting in `source`, under the summary lock every
/// other summary write takes: a reply from an earlier turn settling late
/// then writes after it, keeping the ask, rather than over it.
#[cfg(unix)]
async fn record_ask<S: crate::application::ConversationSummaries + ?Sized>(
    service: &ConversationService,
    metadata: &S,
    source: &ConversationId,
    ask: &nessa_session_view::view::OwnerAsk,
) {
    use crate::application::ConversationSummaries;
    let _writes = service.inner.records.summary_writes().lock(source).await;
    let kept = ConversationSummaries::load(metadata, source).await.unwrap();
    ConversationSummaries::record(
        metadata,
        source,
        nessa_session_view::domain::ConversationSummary::after_asking(kept.as_ref(), ask.clone()),
        "default",
        None,
    )
    .await
    .unwrap();
}

/// Wait until the agent has run turn `execution`.
#[cfg(unix)]
async fn ran(provider: &ProviderFactory, execution: &str) {
    tokio::time::timeout(Duration::from_secs(30), async {
        while !provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|turn| turn == execution)
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the agent never ran {execution}"));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_dset_001_every_writer_settles_through_one_path_and_names_itself() {
    use crate::application::SentFrom;
    use nessa_session_view::view::{
        AskUndo, DecisionActor, OwnerAsk, OwnerAskChoice, OwnerDecisionOutcome,
    };
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask = |key: &str| OwnerAsk {
        assumptions: Vec::new(),
        ask_id: key.repeat(32),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    let settled = |key: &str| {
        let service = service.clone();
        let source = source.clone();
        let ask_id = key.repeat(32);
        async move {
            tokio::time::timeout(Duration::from_secs(30), async {
                loop {
                    let decisions = service
                        .decisions(source.clone(), caller("decisions"))
                        .await
                        .unwrap()
                        .decisions;
                    if let Some(outcome) = decisions
                        .into_iter()
                        .find(|decision| decision.ask.ask_id == ask_id)
                        .and_then(|decision| decision.outcome)
                    {
                        break outcome;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("the ask settles")
        }
    };
    let by = |outcome: OwnerDecisionOutcome| match outcome {
        OwnerDecisionOutcome::Decided {
            settled_by, choice, ..
        } => (settled_by, choice),
        other => panic!("an answer decides, got {other:?}"),
    };
    struct LiveVoiceGrant;
    impl crate::application::VoiceLeaseAuthority for LiveVoiceGrant {
        fn grant_live(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &PrincipalId,
            grant_id: &str,
        ) -> bool {
            grant_id == "voice-grant-1"
        }
        fn lease_live(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &PrincipalId,
        ) -> bool {
            false
        }
        fn expired_lease_end_ms(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &PrincipalId,
        ) -> Option<u64> {
            None
        }
    }
    service.bind_voice_lease_authority(Arc::new(LiveVoiceGrant));
    let answer = |execution: &str, key: &str, text: &str, spoken: Option<bool>| {
        service.submit(
            source.clone(),
            caller(execution),
            execution.into(),
            SubmittedMessage {
                expected_ask_id: Some(key.repeat(32)),
                sent_from: spoken.map(|spoken| SentFrom {
                    client: "nessa-browser".into(),
                    spoken,
                }),
                voice_grant_id: spoken
                    .filter(|flag| *flag)
                    .map(|_| "voice-grant-1".to_owned()),
                ..message(text)
            },
            SubmissionMode::Queue,
        )
    };

    record_ask(&service, metadata.as_ref(), &source, &ask("a")).await;
    settled_send(&service, &source, "typed", "Keep").await;
    assert_eq!(by(settled("a").await), (DecisionActor::Chat, Some(1)));

    record_ask(&service, metadata.as_ref(), &source, &ask("b")).await;
    answer("pill", "b", "Rename", None).await.unwrap();
    assert_eq!(by(settled("b").await), (DecisionActor::Pill, Some(0)));
    assert!(matches!(
        answer("pill-again", "b", "Keep", None).await,
        Err(ConversationError::AskChanged)
    ));
    assert_eq!(by(settled("b").await), (DecisionActor::Pill, Some(0)));

    record_ask(&service, metadata.as_ref(), &source, &ask("c")).await;
    answer("spoken", "c", "Keep", Some(true)).await.unwrap();
    assert_eq!(by(settled("c").await), (DecisionActor::Voice, Some(1)));

    record_ask(&service, metadata.as_ref(), &source, &ask("d")).await;
    let live = service.resolve(&source, &caller("create")).await.unwrap();
    let actor = live
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .invocations[0]
        .actor
        .clone();
    service
        .inner
        .summaries
        .bind_answer(
            &source,
            &"d".repeat(32),
            crate::application::AnswerAttempt {
                execution: nessa_agent_domain::agent_execution::executions::ExecutionId::new(
                    "never-taken",
                )
                .unwrap(),
                actor,
                settlement: nessa_session_view::view::Settlement::decided(DecisionActor::Pill),
            },
        )
        .await
        .unwrap();
    let waiting = service
        .decisions(source.clone(), caller("decisions"))
        .await
        .unwrap()
        .decisions
        .into_iter()
        .find(|decision| decision.ask.ask_id == "d".repeat(32))
        .unwrap();
    assert_eq!(waiting.outcome, None);
    settled_send(&service, &source, "typed-after", "Rename").await;
    assert_eq!(by(settled("d").await), (DecisionActor::Chat, Some(0)));
    retire(service, storage, metadata).await;
}

#[cfg(unix)]
#[tokio::test]
async fn spec_dset_007_only_the_pill_sends_an_ask_back() {
    use crate::application::SentFrom;
    use nessa_session_view::view::{
        AskUndo, DecisionActor, OwnerAsk, OwnerAskChoice, OwnerDecisionOutcome,
    };
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask = |key: &str| OwnerAsk {
        ask_id: key.repeat(32),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        assumptions: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    let outcome = |key: &str| {
        let service = service.clone();
        let source = source.clone();
        let ask_id = key.repeat(32);
        async move {
            service
                .decisions(source, caller("decisions"))
                .await
                .unwrap()
                .decisions
                .into_iter()
                .find(|decision| decision.ask.ask_id == ask_id)
                .and_then(|decision| decision.outcome)
        }
    };
    let rethink = |execution: &str, key: &str, spoken: Option<bool>| {
        service.submit(
            source.clone(),
            caller(execution),
            execution.into(),
            SubmittedMessage {
                expected_ask_id: Some(key.repeat(32)),
                returns_ask: true,
                sent_from: spoken.map(|spoken| SentFrom {
                    client: "nessa-browser".into(),
                    spoken,
                }),
                voice_grant_id: None,
                ..message("  the branch name is fixed by CI. ")
            },
            SubmissionMode::Queue,
        )
    };

    record_ask(&service, metadata.as_ref(), &source, &ask("a")).await;
    assert!(matches!(
        rethink("spoken", "a", Some(true)).await,
        Err(ConversationError::AskChanged)
    ));
    assert_eq!(outcome("a").await, None);
    rethink("pill", "a", None).await.unwrap();
    let returned = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(outcome) = outcome("a").await {
                break outcome;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the ask settles");
    assert!(matches!(
        returned,
        OwnerDecisionOutcome::Returned { ref reason, settled_by: DecisionActor::Pill, .. }
            if reason == "the branch name is fixed by CI."
    ));
    let view = service.read(source.clone(), caller("read")).await.unwrap();
    assert!(view
        .messages
        .iter()
        .any(|each| each.user_text == "Rethink: the branch name is fixed by CI."));
    retire(service, storage, metadata).await;
}

#[cfg(unix)]
#[tokio::test]
async fn dvoice_006_a_call_pauses_auto_pick_before_it_is_handed_out() {
    use crate::application::{VoiceLeaseAuthority, VoiceRead, VoiceReadFailure};
    use nessa_session_view::view::{AskUndo, AutoPick, OwnerAsk, OwnerAskChoice};
    use std::sync::atomic::{AtomicBool, Ordering};
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask = OwnerAsk {
        assumptions: Vec::new(),
        ask_id: "0123456789abcdef0123456789abcdef".into(),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: Some(AutoPick::Allowed),
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    struct StubLease {
        live: AtomicBool,
    }
    impl VoiceLeaseAuthority for StubLease {
        fn grant_live(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &nessa_auth::domain::PrincipalId,
            _grant_id: &str,
        ) -> bool {
            self.live.load(Ordering::Relaxed)
        }
        fn lease_live(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &nessa_auth::domain::PrincipalId,
        ) -> bool {
            self.live.load(Ordering::Relaxed)
        }
        fn expired_lease_end_ms(
            &self,
            _organization_id: &nessa_auth::domain::OrganizationId,
            _principal_id: &nessa_auth::domain::PrincipalId,
        ) -> Option<u64> {
            None
        }
    }
    let lease = Arc::new(StubLease {
        live: AtomicBool::new(true),
    });
    service.bind_voice_lease_authority(lease.clone());
    record_ask(&service, metadata.as_ref(), &source, &ask).await;
    let calls = service.decisions_for_call(&caller("call")).await.unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].ask.ask_id, ask.ask_id);
    let held = service
        .decisions(source.clone(), caller("decisions"))
        .await
        .unwrap()
        .decisions
        .remove(0);
    assert!(held.auto_pick_paused);
    assert_eq!(held.auto_pick_due_at_ms, None);
    service.pick_due().await;
    assert_eq!(
        service
            .decisions(source.clone(), caller("decisions"))
            .await
            .unwrap()
            .decisions
            .remove(0)
            .outcome,
        None
    );
    lease.live.store(false, Ordering::Relaxed);
    let now_ms = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let owner = caller("person");
    service
        .record_call_pause_ended(&owner.organization_id, &owner.principal_id, now_ms)
        .await
        .unwrap();
    let restarted = service
        .decisions(source.clone(), caller("decisions"))
        .await
        .unwrap()
        .decisions
        .remove(0);
    assert!(!restarted.auto_pick_paused);
    assert_eq!(restarted.ask.call_pause_ended_at_ms, Some(now_ms));
    assert_eq!(restarted.auto_pick_due_at_ms, Some(now_ms + 5 * 60 * 1_000));
    service.pick_due().await;
    assert_eq!(
        service
            .decisions(source.clone(), caller("decisions"))
            .await
            .unwrap()
            .decisions
            .remove(0)
            .outcome,
        None
    );
    let source_elapsed = id();
    opened(&service, &provider, &source_elapsed).await;
    settled_send(&service, &source_elapsed, "first-turn", "first ask").await;
    let ask_elapsed = OwnerAsk {
        ask_id: "1123456789abcdef0123456789abcdef".into(),
        ..ask.clone()
    };
    record_ask(&service, metadata.as_ref(), &source_elapsed, &ask_elapsed).await;
    service
        .record_call_pause_ended(&owner.organization_id, &owner.principal_id, 2_000)
        .await
        .unwrap();
    service.pick_due().await;
    assert!(service
        .decisions(source_elapsed.clone(), caller("decisions"))
        .await
        .unwrap()
        .decisions
        .remove(0)
        .outcome
        .is_some());
    assert_eq!(
        service
            .decisions(source.clone(), caller("decisions"))
            .await
            .unwrap()
            .decisions
            .remove(0)
            .outcome,
        None
    );
    assert_eq!(
        service
            .voice_read_ask(&caller("call"), "f".repeat(32).as_str(), VoiceRead::Changes,)
            .await,
        Err(VoiceReadFailure::NotWaiting)
    );
}

/// An ask the agent allowed auto-pick on is answered with its recommended
/// choice once its owner's wait has passed: the answer is the owner's own
/// message, says it was picked for them, and settles that ask only. A pause
/// holds it, and a pick sent for another ask settles nothing.
#[cfg(unix)]
#[tokio::test]
async fn spec_dset_002_a_due_ask_is_answered_with_its_recommended_choice_unless_paused() {
    use crate::application::ConversationSummaries;
    use nessa_session_view::view::{
        AskUndo, AutoPick, DecisionActor, OwnerAsk, OwnerAskChoice, OwnerDecisionOutcome,
    };
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str, undo: AskUndo| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(undo),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    // Asked long ago, so the default five minutes have passed.
    let ask = OwnerAsk {
        assumptions: Vec::new(),
        ask_id: "0123456789abcdef0123456789abcdef".into(),
        question: "Rename the branch?".into(),
        choices: vec![
            choice("Rename", AskUndo::Easy),
            choice("Keep", AskUndo::Easy),
        ],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: Some(AutoPick::Allowed),
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    record_ask(&service, metadata.as_ref(), &source, &ask).await;
    let waiting = || async {
        ConversationSummaries::asks_waiting(metadata.as_ref())
            .await
            .unwrap()
            .into_iter()
            .any(|(id, person)| id == source && person.as_str() == "person")
    };
    // The settle pass reads every waiting question, paused ones too.
    assert!(waiting().await);
    let decision = |service: ConversationService| {
        let source = source.clone();
        async move {
            service
                .decisions(source, caller("decisions"))
                .await
                .unwrap()
                .decisions
                .remove(0)
        }
    };
    assert_eq!(
        decision(service.clone()).await.auto_pick_due_at_ms,
        Some(301_000)
    );

    // Paused, it is neither due nor picked.
    assert!(service
        .pause_auto_pick(source.clone(), caller("pause"), &ask.ask_id, true)
        .await
        .unwrap());
    let paused = decision(service.clone()).await;
    assert!(paused.auto_pick_paused);
    assert!(waiting().await);
    assert_eq!(paused.auto_pick_due_at_ms, None);
    service.pick_due().await;
    assert_eq!(decision(service.clone()).await.outcome, None);
    assert!(service
        .pause_auto_pick(source.clone(), caller("resume"), &ask.ask_id, false)
        .await
        .unwrap());

    service.pick_due().await;
    let picked = decision(service.clone()).await;
    assert_eq!(picked.ask.ask_id, ask.ask_id);
    assert!(
        matches!(
            &picked.outcome,
            Some(OwnerDecisionOutcome::Decided { text, choice: Some(0), settled_by: DecisionActor::AutoPick, .. })
                if text == "Rename. Picked for you on “Rename the branch?”: no answer in 5 minutes."
        ),
        "{:?}",
        picked.outcome
    );
    assert_eq!(picked.auto_pick_due_at_ms, None);
    assert!(!waiting().await);
    // And the agent was sent it, under the ask's own action.
    ran(&provider, "auto-pick-0123456789abcdef0123456789abcdef").await;
    // Settled, it is not paused or picked again.
    assert!(!service
        .pause_auto_pick(source.clone(), caller("late-pause"), &ask.ask_id, true)
        .await
        .unwrap());
    let late = service
        .submit(
            source.clone(),
            caller("late-pill"),
            "late-pill".into(),
            SubmittedMessage {
                expected_ask_id: Some(ask.ask_id.clone()),
                ..message("Keep")
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(late, Err(ConversationError::AskChanged)),
        "{late:?}"
    );
    assert!(matches!(
        decision(service.clone()).await.outcome,
        Some(OwnerDecisionOutcome::Decided {
            settled_by: DecisionActor::AutoPick,
            ..
        })
    ));

    // A pick read as due, whose ask the owner answered before it was sent,
    // sends nothing: the owner's answer stands and the agent gets only it.
    let later = OwnerAsk {
        ask_id: "fedcba9876543210fedcba9876543210".into(),
        asked_at_ms: 2_000,
        shown_at_ms: Some(2_000),
        call_pause_ended_at_ms: None,
        ..ask.clone()
    };
    record_ask(&service, metadata.as_ref(), &source, &later).await;
    let stale = ConversationSummaries::auto_picks_waiting(metadata.as_ref())
        .await
        .unwrap()
        .into_iter()
        .find(|waiting| waiting.ask.ask_id == later.ask_id)
        .expect("the later ask is due");
    settled_send(&service, &source, "owner-answer", "Keep").await;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let preview = ConversationSummaries::load(metadata.as_ref(), &source)
                .await
                .unwrap()
                .and_then(|summary| summary.preview().map(|value| value.as_str().to_owned()));
            if preview.as_deref() == Some("Response: Keep") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("settled turn summary preview lands before next ask");
    let sent = provider.executions.lock().unwrap().len();
    service.auto_pick(&stale).await.unwrap();
    assert_eq!(provider.executions.lock().unwrap().len(), sent);
    let answered = decision(service.clone()).await;
    assert_eq!(answered.ask.ask_id, later.ask_id);
    assert!(
        matches!(
            &answered.outcome,
            Some(OwnerDecisionOutcome::Decided { text, choice: Some(1), settled_by: DecisionActor::Chat, .. })
                if text == "Keep"
        ),
        "{:?}",
        answered.outcome
    );

    let fifth = OwnerAsk {
        ask_id: "abababababababababababababababab".into(),
        asked_at_ms: 5_000,
        shown_at_ms: Some(5_000),
        call_pause_ended_at_ms: None,
        ..ask.clone()
    };
    record_ask(&service, metadata.as_ref(), &source, &fifth).await;
    service.pick_due().await;
    ran(&provider, "auto-pick-abababababababababababababababab").await;
    settled_send(&service, &source, "after-the-pick", "Keep").await;
    let after = decision(service.clone()).await;
    assert!(
        matches!(
            &after.outcome,
            Some(OwnerDecisionOutcome::Decided {
                choice: Some(0),
                settled_by: DecisionActor::AutoPick,
                ..
            })
        ),
        "{:?}",
        after.outcome
    );

    let sixth = OwnerAsk {
        ask_id: "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd".into(),
        asked_at_ms: 6_000,
        shown_at_ms: Some(7_000),
        call_pause_ended_at_ms: None,
        ..ask.clone()
    };
    record_ask(&service, metadata.as_ref(), &source, &sixth).await;
    assert_eq!(
        decision(service.clone()).await.auto_pick_due_at_ms,
        Some(307_000)
    );
    let looked = ConversationSummaries::auto_picks_waiting(metadata.as_ref())
        .await
        .unwrap()
        .into_iter()
        .find(|waiting| waiting.ask.ask_id == sixth.ask_id)
        .expect("the sixth ask is due");
    assert!(service
        .pause_auto_pick(
            source.clone(),
            caller("pause-after-look"),
            &sixth.ask_id,
            true
        )
        .await
        .unwrap());
    let sent = provider.executions.lock().unwrap().len();
    service.auto_pick(&looked).await.unwrap();
    assert_eq!(provider.executions.lock().unwrap().len(), sent);
    let held = decision(service.clone()).await;
    assert_eq!(held.ask.ask_id, sixth.ask_id);
    assert_eq!(held.outcome, None);
    assert!(held.auto_pick_paused);
    retire(service, storage, metadata).await;
}

#[cfg(unix)]
#[tokio::test]
async fn spec_dset_006_withdraw_takes_only_the_waiting_ask_of_that_person() {
    use nessa_session_view::view::{
        AskUndo, DecisionActor, OwnerAsk, OwnerAskChoice, OwnerDecisionOutcome,
    };
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask = |key: &str| OwnerAsk {
        assumptions: Vec::new(),
        ask_id: key.repeat(32),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    let newest = |service: ConversationService| {
        let source = source.clone();
        async move {
            service
                .decisions(source, caller("decisions"))
                .await
                .unwrap()
                .decisions
                .remove(0)
        }
    };

    record_ask(&service, metadata.as_ref(), &source, &ask("a")).await;
    service
        .withdraw_asks_of(&source, "someone-else")
        .await
        .unwrap();
    assert_eq!(newest(service.clone()).await.outcome, None);
    service.withdraw_asks_of(&source, "person").await.unwrap();
    assert!(matches!(
        newest(service.clone()).await.outcome,
        Some(OwnerDecisionOutcome::Withdrawn { .. })
    ));

    record_ask(&service, metadata.as_ref(), &source, &ask("b")).await;
    settled_send(&service, &source, "answer-b", "Keep").await;
    service.withdraw_asks_of(&source, "person").await.unwrap();
    let kept = newest(service.clone()).await;
    assert_eq!(kept.ask.ask_id, "b".repeat(32));
    assert!(
        matches!(
            kept.outcome,
            Some(OwnerDecisionOutcome::Decided {
                settled_by: DecisionActor::Chat,
                ..
            })
        ),
        "{:?}",
        kept.outcome
    );
    retire(service, storage, metadata).await;
}

/// An agent asks its owner to raise the chat's access: the ask is admitted
/// under `owner.request_access` and audited, and Nessa writes it, the agent
/// giving only the access and why. A reason that is not one line is refused
/// before admission. (A chat already at that access or more is not asked;
/// this fixture's agent runs only at Ask, so that rule is
/// `RaisedAccess::held_at`'s test, in nessa-protocol.)
#[cfg(unix)]
#[tokio::test]
async fn an_access_request_is_nessas_card_with_the_agents_reason() {
    use nessa_session_view::view::{RaisedAccess, ACCESS_APPROVE, ACCESS_DECLINE};
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "set up the toolchain").await;
    let _ = tokio::time::timeout(Duration::ZERO, provider.execution_started.notified()).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    let listed_id = source.to_string();
    let row = |service: ConversationService| {
        let listed_id = listed_id.clone();
        async move {
            let listed = service.list(caller("list"), false).await.unwrap();
            listed
                .conversations
                .into_iter()
                .find(|row| row.conversation_id == listed_id)
                .unwrap()
                .ask
        }
    };

    // The agent words only the reason; a question of its own is off-schema.
    let worded = client
        .call(
            "request_access",
            json!({"access":"full","reason":"Installs tools.","question":"Please?"}),
        )
        .await;
    assert_eq!(worded["isError"], true, "{worded}");
    let two_lines = client
        .call(
            "request_access",
            json!({"access":"full","reason":"Installs tools.\nAnd more."}),
        )
        .await;
    assert_eq!(two_lines["isError"], true, "{two_lines}");
    assert_eq!(two_lines["structuredContent"]["error"], "ask_not_one_line");
    let asking_less = client
        .call(
            "request_access",
            json!({"access":"ask","reason":"Nothing."}),
        )
        .await;
    assert_eq!(asking_less["isError"], true, "{asking_less}");
    assert!(audit.records.lock().unwrap().is_empty());
    assert_eq!(row(service.clone()).await, None);

    let asked = client
        .call(
            "request_access",
            json!({"access":"full","reason":"The toolchain installs outside the project."}),
        )
        .await;
    assert_eq!(asked["isError"], false, "{asked}");
    {
        let records = audit.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tool, "request_access");
        assert!(records[0].allowed);
        assert_eq!(records[0].policies, ["owner.request_access"]);
    }
    let kept = row(service.clone()).await.expect("the row carries the ask");
    assert_eq!(
        kept.ask_id,
        asked["structuredContent"]["askId"].as_str().unwrap()
    );
    assert_eq!(kept.access, Some(RaisedAccess::Full));
    assert_eq!(kept.question, "Allow full access in this chat?");
    assert_eq!(
        kept.choices
            .iter()
            .map(|choice| choice.label.as_str())
            .collect::<Vec<_>>(),
        [ACCESS_APPROVE, ACCESS_DECLINE]
    );
    // Not now is recommended, and nothing may pick for the person.
    assert_eq!(kept.recommended, 1);
    assert!(kept.access.is_some());
    assert_eq!(kept.reason, "The toolchain installs outside the project.");
    assert!(kept.check().is_ok());

    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release);
    // The person's next message answers it, whatever it says.
    settled_send(&service, &source, "answer-turn", ACCESS_DECLINE).await;
    assert_eq!(row(service.clone()).await, None);

    // Another chat at ask is asked for auto too. (Which access holds which
    // is RaisedAccess::held_at's, tested with the ask's words; this fixture's
    // agent runs only at ask.)
    let asking = id();
    service
        .create(
            asking.clone(),
            caller("create-asking"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .request_access(
                &asking,
                &PrincipalId::new("person").unwrap(),
                RaisedAccess::Auto,
                "b".repeat(32),
                "Needs it.".into()
            )
            .await
            .unwrap(),
        crate::application::AccessRequestOutcome::Asked
    );
    retire(service, storage, metadata).await;
}

/// Reports saved by one run of the gateway are delivered by the next: a turn
/// that finished before the restart reports its outcome, and one the earlier
/// run never finished reports that it was interrupted. Each leaves the store
/// once its parent has it.
#[cfg(unix)]
#[tokio::test]
async fn saved_thread_reports_are_delivered_after_a_restart() {
    use crate::application::ThreadReportStore;
    use crate::infrastructure::LocalThreadReports;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let private = directory.path().join("reports");
    nessa_local_storage::create_directory(&private).unwrap();
    let saved = private.join("thread-reports.sqlite3");
    let source = id();
    let worker = id();
    let report = |execution: &str| ThreadReport {
        parent: source.clone(),
        caller: caller(&format!("{execution}-action")),
        execution: format!("{execution}-report"),
    };
    {
        let provider = Arc::new(ProviderFactory::default());
        let (service, storage, metadata) = fixture(&root, provider.clone());
        service.bind_commands(storage.clone());
        let reports = Arc::new(LocalThreadReports::open(&saved).unwrap());
        service.bind_thread_reports(reports.clone());
        opened(&service, &provider, &source).await;
        opened(&service, &provider, &worker).await;
        finish_turn(&service, &provider, &worker, "done").await;
        // The turn's scheduling has settled, so its after-hook has returned
        // without these rows. A run that stopped before it could deliver
        // leaves them.
        for execution in ["done", "never"] {
            assert_eq!(
                service
                    .report_thread_turn(worker.clone(), execution.into(), report(execution))
                    .await,
                ReportRegistration::Registered
            );
        }
        assert_eq!(
            reports.pending().await.unwrap().len(),
            2,
            "registered after settlement"
        );
        for _ in 0..64 {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            reports.pending().await.unwrap().len(),
            2,
            "the finished turn's look took a report registered after it settled"
        );
        retire(service, storage, metadata).await;
    }
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    service.bind_commands(storage.clone());
    let store = Arc::new(LocalThreadReports::open(&saved).unwrap());
    service.bind_thread_reports(store.clone());
    // A retry of the send before the start reads its report keeps it the
    // earlier run's.
    assert_eq!(
        service
            .report_thread_turn(worker.clone(), "never".into(), report("never"))
            .await,
        ReportRegistration::Registered
    );
    assert_eq!(service.resume_thread_reports().await.unwrap(), 2);
    let reports = reports_in(&service, &source, 2).await;
    assert_eq!(reports.len(), 2, "{reports:?}");
    let done = reports
        .iter()
        .find(|text| text.contains("execution done)"))
        .unwrap();
    assert!(done.contains(": completed."), "{done}");
    let never = reports
        .iter()
        .find(|text| text.contains("execution never)"))
        .unwrap();
    assert!(never.contains(": interrupted."), "{never}");
    assert!(
        never.contains("The gateway restarted before the turn finished."),
        "{never}"
    );
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while !store.pending().await.unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("delivered reports leave the store");
    retire(service, storage, metadata).await;
}

/// A report is whole within the parent's input limit, however long the reply.
#[test]
fn a_long_reply_is_cut_so_the_whole_report_fits_the_input_limit() {
    let limit = ConversationLimits::default().max_input_bytes;
    let text = crate::application::service::report_text_for_test(
        &id(),
        "turn",
        "completed",
        Some("é".repeat(limit)),
        limit,
    );
    assert!(text.len() <= limit, "{} > {limit}", text.len());
    assert!(text.ends_with("\n[cut to fit]"));
    // A limit smaller than the report's own heading still holds.
    for limit in [0, 5, 40] {
        let text = crate::application::service::report_text_for_test(
            &id(),
            "turn",
            "completed",
            Some("reply".into()),
            limit,
        );
        assert!(text.len() <= limit, "{} > {limit}", text.len());
    }
}

/// The report's first line is a contract with the desktop, which shows a
/// report as one line naming the chat and how its turn ended
/// (`src/desktop/workspace/model/thread-report.ts`). Both read the same cases.
#[test]
fn a_report_heading_is_the_one_the_desktop_reads() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/thread-report.json"))
            .expect("the shared cases parse");
    for case in cases["cases"].as_array().expect("cases") {
        let child = ConversationId::new(case["child"].as_str().unwrap()).unwrap();
        let reply = case["reply"].as_str().map(str::to_owned);
        let text = crate::application::service::report_text_for_test(
            &child,
            case["execution"].as_str().unwrap(),
            case["outcome"].as_str().unwrap(),
            reply,
            ConversationLimits::default().max_input_bytes,
        );
        assert_eq!(text.lines().next(), case["header"].as_str());
    }
    // Every outcome a report can name is a case the desktop reads.
    let named: Vec<&str> = cases["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(|case| case["outcome"].as_str().unwrap())
        .collect();
    for outcome in crate::application::service::report_outcomes_for_test() {
        assert!(named.contains(&outcome), "no shared case for {outcome}");
    }
}

/// Holds a save that wrote its row, so a test can act between a send's save
/// and its registration. A save that found the row already there is not held.
#[cfg(unix)]
struct HeldSave {
    store: Arc<crate::infrastructure::LocalThreadReports>,
    saved: tokio::sync::Notify,
    release: tokio::sync::Semaphore,
}
#[cfg(unix)]
impl crate::application::ThreadReportStore for HeldSave {
    fn save(
        &self,
        report: &crate::application::PendingReport,
    ) -> crate::application::ConversationFuture<'_, bool> {
        let report = report.clone();
        Box::pin(async move {
            let wrote = self.store.save(&report).await?;
            self.saved.notify_one();
            if wrote {
                let _ = self.release.acquire().await.unwrap();
            }
            Ok(wrote)
        })
    }
    fn settle(
        &self,
        child: &ConversationId,
        report: &str,
    ) -> crate::application::ConversationFuture<'_, ()> {
        self.store.settle(child, report)
    }
    fn forget_conversation(
        &self,
        id: &ConversationId,
    ) -> crate::application::ConversationFuture<'_, ()> {
        self.store.forget_conversation(id)
    }
    fn pending(
        &self,
    ) -> crate::application::ConversationFuture<'_, Vec<crate::application::PendingReport>> {
        self.store.pending()
    }
}

/// A start that reads the store between a send's save and its registration
/// leaves that report to the send: it is not reported interrupted.
#[cfg(unix)]
#[tokio::test]
async fn a_start_reading_a_report_this_run_saved_leaves_it_to_its_send() {
    use crate::application::ThreadReportStore;
    use crate::infrastructure::LocalThreadReports;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let private = directory.path().join("reports");
    nessa_local_storage::create_directory(&private).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    service.bind_commands(storage.clone());
    let store = Arc::new(HeldSave {
        store: Arc::new(LocalThreadReports::open(&private.join("thread-reports.sqlite3")).unwrap()),
        saved: tokio::sync::Notify::new(),
        release: tokio::sync::Semaphore::new(0),
    });
    service.bind_thread_reports(store.clone());
    let source = id();
    let worker = id();
    opened(&service, &provider, &source).await;
    opened(&service, &provider, &worker).await;
    let saved = store.saved.notified();
    let registering = {
        let service = service.clone();
        let (worker, source) = (worker.clone(), source.clone());
        tokio::spawn(async move {
            service
                .report_thread_turn(
                    worker,
                    "later".into(),
                    ThreadReport {
                        parent: source,
                        caller: caller("later-action"),
                        execution: "later-report".into(),
                    },
                )
                .await
        })
    };
    saved.await;
    assert_eq!(service.resume_thread_reports().await.unwrap(), 1);
    store.release.add_permits(1);
    assert_eq!(registering.await.unwrap(), ReportRegistration::Registered);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(service.inner.sending.thread_reports.waiting(), 1);
    assert_eq!(
        store.pending().await.unwrap().len(),
        1,
        "the report still waits for its turn"
    );
    retire(service, storage, metadata).await;
}

/// Two registrations of the same report at once: the second waits for the
/// first, and the report is this run's, not an earlier run's restored one.
#[cfg(unix)]
#[tokio::test]
async fn a_second_registration_of_a_report_at_once_does_not_mark_it_restored() {
    use crate::infrastructure::LocalThreadReports;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let private = directory.path().join("reports");
    nessa_local_storage::create_directory(&private).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    service.bind_commands(storage.clone());
    let store = Arc::new(HeldSave {
        store: Arc::new(LocalThreadReports::open(&private.join("thread-reports.sqlite3")).unwrap()),
        saved: tokio::sync::Notify::new(),
        release: tokio::sync::Semaphore::new(0),
    });
    service.bind_thread_reports(store.clone());
    let source = id();
    let worker = id();
    opened(&service, &provider, &source).await;
    opened(&service, &provider, &worker).await;
    let register = || {
        let service = service.clone();
        let (worker, source) = (worker.clone(), source.clone());
        tokio::spawn(async move {
            service
                .report_thread_turn(
                    worker,
                    "later".into(),
                    ThreadReport {
                        parent: source,
                        caller: caller("later-action"),
                        execution: "later-report".into(),
                    },
                )
                .await
        })
    };
    let saved = store.saved.notified();
    let first = register();
    saved.await;
    let second = register();
    tokio::time::sleep(Duration::from_millis(100)).await;
    store.release.add_permits(1);
    assert_eq!(first.await.unwrap(), ReportRegistration::Registered);
    assert_eq!(second.await.unwrap(), ReportRegistration::AlreadyWaiting);
    service.turns_ended(&worker);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        service.inner.sending.thread_reports.waiting(),
        1,
        "a turn not yet sent is not reported interrupted"
    );
    retire(service, storage, metadata).await;
}

#[cfg(unix)]
#[path = "publish_file.rs"]
mod publish_file_tests;
#[cfg(unix)]
#[path = "thread_report_settlement.rs"]
mod thread_report_settlement_tests;

/// An admitted tool may return after the person stopped its source. A whole
/// reply callback for that exact stopped execution must leave the child's
/// durable report for later person input; it cannot acknowledge a new turn.
/// This exercises the trusted application callback, not a physical MCP write.
#[tokio::test]
async fn a_stopped_source_reply_claim_retains_the_durable_child_report() {
    stopped_source_reply_claim(false).await;
}

#[tokio::test]
async fn a_stopped_canonical_successor_retains_the_original_sources_delayed_reply() {
    stopped_source_reply_claim(true).await;
}

async fn stopped_source_reply_claim(resume_source: bool) {
    struct Receipts {
        storage: Arc<dyn CreationStorage>,
        fail: AtomicBool,
        failures: AtomicUsize,
    }
    impl CreationStorage for Receipts {
        fn open_creation(
            &self,
            principal: String,
            request: String,
            create: bool,
        ) -> CreationFuture<'_, Option<Arc<dyn CreationStorageLease>>> {
            self.storage.open_creation(principal, request, create)
        }
        fn creations(&self, principal: String) -> CreationFuture<'_, Vec<CreationReceipt>> {
            self.storage.creations(principal)
        }
        fn mutations(&self, principal: String) -> CreationFuture<'_, Vec<MutationReceipt>> {
            Box::pin(async move {
                if self.fail.load(Ordering::SeqCst) {
                    self.failures.fetch_add(1, Ordering::SeqCst);
                    return Err(CreationStorageError::Storage(StorageError::Busy));
                }
                self.storage.mutations(principal).await
            })
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let receipts = Arc::new(Receipts {
        storage: storage.clone(),
        fail: AtomicBool::new(false),
        failures: AtomicUsize::new(0),
    });
    service.bind_commands(receipts.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    service.bind_agent_tool_audit(Arc::new(Audit::default()));
    let reports = Arc::new(LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap());
    service.bind_thread_reports(reports.clone());
    let parent = id();
    opened(&service, &provider, &parent).await;
    let release_parent = hold_turn(&service, &provider, &parent, "source-turn").await;
    tokio::time::timeout(Duration::from_secs(10), async {
        while provider.execution_gate.lock().unwrap().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let (caller_connected, stop) = tokio::sync::watch::channel(false);
    let child = id();
    let create = service
        .admit_agent_tool(
            parent.clone(),
            "create-call".into(),
            "create_thread".into(),
            Some(child.clone()),
            AgentToolRequest {
                logical: "create-child".into(),
                command: "create-child".into(),
            },
            stop.clone(),
        )
        .await
        .unwrap();
    service
        .create_owned_thread(create, child.clone(), RequestedConversation::default())
        .await
        .unwrap();
    let release_child = hold_turn(&service, &provider, &child, "child-turn").await;
    tokio::time::timeout(Duration::from_secs(10), async {
        while provider.execution_gate.lock().unwrap().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let source = service
        .admit_agent_tool(
            parent.clone(),
            "subscribe-call".into(),
            "subscribe".into(),
            Some(child.clone()),
            AgentToolRequest {
                logical: "subscribe-child".into(),
                command: "subscribe-child".into(),
            },
            stop,
        )
        .await
        .unwrap();
    assert_eq!(source.execution(), "source-turn");
    assert_eq!(
        service
            .report_thread_turn(
                child.clone(),
                "child-turn".into(),
                ThreadReport {
                    parent: parent.clone(),
                    caller: source.caller(),
                    execution: "claim-report".into(),
                },
            )
            .await,
        ReportRegistration::Registered
    );
    let held = service.await_thread_turn(&child, "child-turn", source.conversation());
    let release_child = if resume_source {
        // A whole reply is already available when its delivered callback detaches.
        // Keep the independent await guard while comparing old and later sources.
        drop(release_child);
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if matches!(
                    service
                        .thread_turn_end(&child, &caller("whole-child-reply"), "child-turn")
                        .await,
                    ThreadTurn::Ended("completed", _)
                ) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        None
    } else {
        Some(release_child)
    };
    let source = Arc::new(source);
    // The delivered callback already exists independently of its caller. Hold
    // it before the receipt observation, just as a delayed detached task can be.
    let (release_callback, callback_gate) = oneshot::channel();
    let (callback_started, started_callback) = oneshot::channel();
    let callback = tokio::spawn({
        let (service, child, source) = (service.clone(), child.clone(), source.clone());
        let awaited = service.await_thread_turn(&child, "child-turn", source.conversation());
        async move {
            callback_started.send(()).unwrap();
            callback_gate.await.unwrap();
            service
                .claim_thread_report(&child, "child-turn", &source)
                .await;
            drop(awaited);
        }
    });
    tokio::time::timeout(Duration::from_secs(10), started_callback)
        .await
        .unwrap()
        .unwrap();
    let (release_parent, stopped_execution, before_resume) = if resume_source {
        // Same service and process: suspension owes A, and the SDK admits B.
        // A made-up resumed-looking identifier cannot establish this relation.
        let admission = service.inner.thread_admission.lock().await;
        super::parent_stop::suspend_child_turn(&service, &provider, &parent, release_parent).await;
        // The existing host owner releases the suspended runner's slot without
        // declining its owed work. Keep this service and detached callback.
        let slot = service
            .inner
            .conversations
            .lock()
            .await
            .get(&parent)
            .cloned()
            .unwrap();
        let actor = caller("reopen-suspended-source").actor().unwrap();
        service
            .stop_slot(
                &parent,
                slot,
                StopBy {
                    actor: &actor,
                    ended_by: &McpAppInitiator::System,
                    cause: LeaseEndCause::Stopped,
                    end: AgentEnd::Suspend,
                },
                crate::application::service::ConfirmedClose::ReleaseSlot,
            )
            .await
            .unwrap();
        let live = service
            .resolve(&parent, &caller("resume-source"))
            .await
            .unwrap();
        let original = ExecutionId::new(source.execution()).unwrap();
        let owed = live
            .agent
            .owed_turns()
            .await
            .into_iter()
            .find(|turn| turn.execution_id() == &original)
            .unwrap();
        let (release, gate) = oneshot::channel();
        let before_resume = live
            .agent
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .invocations;
        *provider.execution_gate.lock().unwrap() = Some(gate);
        let started = provider.execution_started.notified();
        let Resumed::Continued(resumed) = live
            .agent
            .resume_turn(&owed, caller("canonical-resume").actor().unwrap())
            .await
            .unwrap()
        else {
            panic!("the suspended original source must actually resume")
        };
        tokio::time::timeout(Duration::from_secs(10), started)
            .await
            .unwrap();
        let history = live.agent.session_manager().snapshot().await.unwrap();
        assert_eq!(
            resumed_turn_id(&history.invocations, &original),
            Some(resumed.id().clone())
        );
        assert_ne!(resumed.id(), &original);
        let successor = resumed.id().as_str().to_owned();
        drop((admission, resumed, live));
        (release, successor, Some(before_resume))
    } else {
        (release_parent, source.execution().to_owned(), None)
    };
    service
        .stop_command(
            storage.clone(),
            parent.clone(),
            caller("human-stop"),
            stopped_execution.clone(),
        )
        .await
        .unwrap();
    let finish_cancelled = || {
        provider
            .execution_updates
            .lock()
            .unwrap()
            .push(ExecutionUpdate::Finished(ExecutionOutcome::Cancelled));
        *provider.execution_reply.lock().unwrap() = Some(
            providers::ProviderExecutionReply::Finished(providers::ExecutionReport::new(
                Some(Ok(ExecutionOutcome::Cancelled)),
                None,
                providers::ProviderSessionState::Usable,
            )),
        );
    };
    if let Some(release_child) = release_child {
        finish_cancelled();
        release_child.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if matches!(
                    service
                        .thread_turn_end(&child, &caller("view-child"), "child-turn")
                        .await,
                    ThreadTurn::Ended("cancelled", _)
                ) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
    finish_cancelled();
    release_parent.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if matches!(
                service
                    .thread_turn_end(&parent, &caller("view-parent"), &stopped_execution)
                    .await,
                ThreadTurn::Ended("cancelled", _)
            ) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let stopped = service
        .stopped_report_executions(&parent, &source.caller())
        .await
        .unwrap();
    assert!(stopped.contains(&stopped_execution));
    assert_eq!(stopped.contains(source.execution()), !resume_source);
    let missing_history_denied = !source_chain_is_unstopped(source.execution(), None, &stopped);
    let stale_history_denied = if let Some(history) = &before_resume {
        assert!(history
            .iter()
            .all(|record| record.request.execution_id.as_str() != stopped_execution));
        !source_chain_is_unstopped(source.execution(), Some(history), &stopped)
    } else {
        true
    };
    assert_eq!(reports.pending().await.unwrap().len(), 1);

    // The caller connection still exists. This is the late whole-reply
    // callback's current application call, after real durable Stop evidence.
    receipts.fail.store(true, Ordering::SeqCst);
    service
        .claim_thread_report(&child, "child-turn", &source)
        .await;
    assert!(receipts.failures.load(Ordering::SeqCst) > 0);
    assert_eq!(reports.pending().await.unwrap().len(), 1);
    receipts.fail.store(false, Ordering::SeqCst);
    release_callback.send(()).unwrap();
    callback.await.unwrap();
    let after_callback = reports.pending().await.unwrap().len();
    let reopened = LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap();
    let after_reopen = reopened.pending().await.unwrap().len();
    drop(reopened);
    let parent_live = service
        .resolve(&parent, &caller("view-parent"))
        .await
        .unwrap();
    assert!(parent_live.agent.owed_turns().await.is_empty());
    let before_later_source = parent_live
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .invocations;
    assert!(
        provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .all(|id| !id.starts_with("thread-report-")),
        "Stop and the child report did not restart the parent"
    );

    // A genuine later person input starts a new turn. Keeping the old
    // await guard excludes report dispatch while comparing both callbacks.
    let (release_next, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let started = provider.execution_started.notified();
    service
        .submit_command(
            storage.clone(),
            parent.clone(),
            caller("later-person"),
            Initiation::owner(),
            false,
            "later-source-turn".into(),
            SubmittedMessage {
                text: "continue".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        started.await;
        while provider.execution_gate.lock().unwrap().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    service
        .claim_thread_report(&child, "child-turn", &source)
        .await;
    let after_old_source = reports.pending().await.unwrap().len();
    let fresh = service
        .admit_agent_tool(
            parent.clone(),
            "later-subscribe-call".into(),
            "subscribe".into(),
            Some(child.clone()),
            AgentToolRequest {
                logical: "later-subscribe".into(),
                command: "later-subscribe".into(),
            },
            caller_connected.subscribe(),
        )
        .await
        .unwrap();
    assert_eq!(fresh.execution(), "later-source-turn");
    let history = parent_live
        .agent
        .session_manager()
        .snapshot()
        .await
        .unwrap();
    let missing_source_denied =
        !source_chain_is_unstopped(fresh.execution(), Some(&before_later_source), &stopped);
    let fresh_source_allowed =
        source_chain_is_unstopped(fresh.execution(), Some(&history.invocations), &stopped);
    let old_source_denied =
        !source_chain_is_unstopped(source.execution(), Some(&history.invocations), &stopped);
    service
        .claim_thread_report(&child, "child-turn", &fresh)
        .await;
    assert!(reports.pending().await.unwrap().is_empty());
    drop(held);
    drop(release_next);
    retire(service, storage, metadata).await;
    assert_eq!(
        after_callback, 1,
        "the stopped source chain cannot pay its report"
    );
    assert_eq!(
        after_reopen, 1,
        "the retained report survives SQLite reopen"
    );
    assert_eq!(
        after_old_source, 1,
        "later input cannot revive the old callback"
    );
    assert!(
        missing_history_denied,
        "unavailable source history retains the report"
    );
    assert!(
        stale_history_denied,
        "a real pre-resume snapshot cannot negate a newer Stop receipt"
    );
    assert!(
        missing_source_denied,
        "missing source admission retains the report"
    );
    assert!(
        fresh_source_allowed,
        "the new genuine source is outside the stopped continuation chain"
    );
    assert!(
        old_source_denied,
        "later input does not erase the original source relationship"
    );
    let reopened = LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap();
    assert!(reopened.pending().await.unwrap().is_empty());
}

/// A governed principal's chat whose turn has settled, with an ask waiting
/// that auto-pick will answer, is still at work: the answer arrives from
/// the service with no credential, so it must find the chat busy. The
/// principal's stop pauses that ask, leaving it for a person.
#[cfg(unix)]
#[tokio::test]
async fn an_ask_auto_pick_will_answer_keeps_a_governed_chat_at_work_until_its_stop() {
    use nessa_session_view::view::{AskUndo, AutoPick, OwnerAsk, OwnerAskChoice};
    struct GovernAll;
    impl crate::application::PrincipalAdmission for GovernAll {
        fn governs(&self, _: &nessa_auth::domain::PrincipalId) -> bool {
            true
        }
        fn admit<'a>(
            &'a self,
            _: &'a ConversationCaller,
            _: crate::application::PrincipalUsage,
        ) -> nessa_auth::application::ports::PortFuture<'a, bool, ()> {
            Box::pin(async { Ok(true) })
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, metadata) = fixture(&root, provider.clone());
    service.bind_principal_admission(Arc::new(GovernAll));
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "first ask").await;
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask = OwnerAsk {
        assumptions: Vec::new(),
        ask_id: "0123456789abcdef0123456789abcdef".into(),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        // Not yet due, so nothing answers it during the test.
        asked_at_ms: u64::MAX / 2,
        shown_at_ms: Some(4_000_000_000_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: Some(AutoPick::Allowed),
        background: None,
        steps: Vec::new(),
        asked_of: None,
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    let busy = |service: ConversationService| async move {
        service
            .principal_activity(&caller("activity"))
            .await
            .unwrap()
            .busy
    };
    // The turn asked, then settled: the ask is what is left of its work.
    record_ask(&service, metadata.as_ref(), &source, &ask).await;
    assert_eq!(busy(service.clone()).await, 1);
    assert_eq!(service.stop_principal(&caller("stop")).await.unwrap(), 1);
    let decision = service
        .decisions(source.clone(), caller("decisions"))
        .await
        .unwrap()
        .decisions
        .remove(0);
    assert!(decision.auto_pick_paused);
    assert_eq!(busy(service.clone()).await, 0);
}

#[cfg(unix)]
#[tokio::test]
async fn thread_tools_answer_temporarily_unavailable_while_thread_admission_stays_held() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, _metadata) = fixture(&root, provider.clone());
    super::parent_stop::bind(&service, &storage, &root, true).await;
    service.bind_agent_tool_audit(Arc::new(Audit::default()));
    let source = id();
    opened(&service, &provider, &source).await;
    let release = hold_turn(&service, &provider, &source, "source-turn").await;
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (mut client, _serving) =
        McpClient::connect(relay.clone(), digest, grant.environment()[0].1.clone()).await;
    let created = client
        .call(
            "create_thread",
            json!({"requestId":"worker-create","message":"first work"}),
        )
        .await;
    assert_eq!(created["isError"], false, "{created}");
    let worker = created["structuredContent"]["threadId"]
        .as_str()
        .unwrap()
        .to_owned();

    let held = service.inner.thread_admission.clone().lock_owned().await;
    let started = std::time::Instant::now();
    let waiting = client
        .call(
            "create_thread",
            json!({"requestId":"second-create","message":"first work"}),
        )
        .await;
    assert_eq!(
        waiting["structuredContent"]["error"], "temporarily_unavailable",
        "{waiting}"
    );
    let sending = client
        .call(
            "send_message",
            json!({"threadId":worker,"message":"work","requestId":"worker-send"}),
        )
        .await;
    assert_eq!(
        sending["structuredContent"]["error"], "temporarily_unavailable",
        "{sending}"
    );
    assert!(started.elapsed() < Duration::from_secs(10 + 2));
    drop(held);

    let retried = client
        .call(
            "create_thread",
            json!({"requestId":"second-create","message":"first work"}),
        )
        .await;
    assert_eq!(retried["isError"], false, "{retried}");
    drop(release);
}

#[cfg(unix)]
#[tokio::test]
async fn spec_dset_010_explain_cedar_and_service_rules() {
    use crate::application::{ConversationSummaries, DecisionRecentActor, EXPLAIN_WINDOW_MS};
    use nessa_session_view::view::{AskUndo, OwnerAsk, OwnerAskChoice};

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, metadata) = fixture(&root, provider.clone());
    let source = id();
    opened(&service, &provider, &source).await;
    settled_send(&service, &source, "first-turn", "start").await;

    let choice = |label: &str, undo: AskUndo| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label}."),
        undo: Some(undo),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
    };
    let ask_id = "11111111111111111111111111111111".to_owned();
    let ask = OwnerAsk {
        assumptions: Vec::new(),
        ask_id: ask_id.clone(),
        question: "Ship on Friday?".into(),
        choices: vec![
            choice("Ship Friday", AskUndo::Easy),
            choice("Monday instead", AskUndo::Easy),
        ],
        recommended: 0,
        reason: "Fastest".into(),
        asked_at_ms: 100_000,
        shown_at_ms: Some(100_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    record_ask(&service, metadata.as_ref(), &source, &ask).await;

    let other_org_unsettled = service
        .explain_decision(
            ConversationCaller {
                organization_id: OrganizationId::new("other-org").unwrap(),
                ..caller("explain-other-org-unsettled")
            },
            None,
            ask_id.clone(),
            "Cross-org probe".into(),
        )
        .await;
    assert!(
        matches!(other_org_unsettled, Err(ConversationError::NotFound)),
        "{other_org_unsettled:?}"
    );

    let unsettled = service
        .explain_decision(
            caller("explain-unsettled"),
            Some(source.clone()),
            ask_id.clone(),
            "Too early".into(),
        )
        .await;
    assert!(
        matches!(unsettled, Err(ConversationError::AskNotSettled)),
        "{unsettled:?}"
    );

    service
        .submit(
            source.clone(),
            caller("pill-answer"),
            "pill-answer".into(),
            SubmittedMessage {
                expected_ask_id: Some(ask_id.clone()),
                ..message("Monday instead")
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();

    let wrong_conv = service
        .explain_decision(
            caller("explain-wrong-conv"),
            Some(ConversationId::new("00000000-0000-4000-8000-000000000099").unwrap()),
            ask_id.clone(),
            "Wrong chat".into(),
        )
        .await;
    assert!(
        matches!(wrong_conv, Err(ConversationError::NotFound)),
        "{wrong_conv:?}"
    );

    let first = service
        .explain_decision(
            caller("explain-1"),
            Some(source.clone()),
            ask_id.clone(),
            "Nobody watches Friday releases".into(),
        )
        .await
        .unwrap();
    assert_eq!(first.ask_id, ask_id);
    assert_eq!(first.reason, "Nobody watches Friday releases");

    let second = service
        .explain_decision(
            caller("explain-2"),
            None,
            ask_id.clone(),
            "Keep Fridays quiet".into(),
        )
        .await
        .unwrap();
    assert_eq!(second.reason, "Keep Fridays quiet");

    let other_caller = ConversationCaller {
        principal_id: PrincipalId::new("someone-else").unwrap(),
        ..caller("explain-other")
    };
    let denied = service
        .explain_decision(other_caller, None, ask_id.clone(), "Other person".into())
        .await;
    assert!(
        matches!(denied, Err(ConversationError::NotFound)),
        "{denied:?}"
    );

    let row_after =
        ConversationSummaries::decision_by_ask(metadata.as_ref(), Some(&source), &ask_id)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(row_after.reason.as_deref(), Some("Keep Fridays quiet"));

    let overview = service
        .decision_overview(caller("overview"), None)
        .await
        .unwrap();
    assert_eq!(overview.totals.decided, 1);
    assert_eq!(overview.totals.by_you, 1);
    assert_eq!(overview.totals.against, 1);
    assert_eq!(overview.recent.len(), 1);
    assert!(!overview.truncated);
    assert_eq!(overview.recent[0].by, DecisionRecentActor::You);
    assert_eq!(overview.recent[0].answer, "Monday instead");
    assert_eq!(
        overview.recent[0].taught.as_deref(),
        Some("Said \u{201C}Keep Fridays quiet\u{201D}")
    );

    let log_page = service
        .decision_log(caller("log"), None, None, Some(10))
        .await
        .unwrap();
    assert_eq!(log_page.rows.len(), 1);
    assert!(log_page.rows[0].against_recommendation);
    assert_eq!(
        log_page.rows[0].row.reason.as_deref(),
        Some("Keep Fridays quiet")
    );

    let old_ask_id = "22222222222222222222222222222222".to_owned();
    let old_ask = OwnerAsk {
        ask_id: old_ask_id.clone(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        ..ask.clone()
    };
    let old_summary =
        nessa_session_view::domain::ConversationSummary::after_asking(None, old_ask.clone())
            .answering(
                Some(&old_ask_id),
                "Monday instead",
                nessa_session_view::view::Settlement::decided(
                    nessa_session_view::view::DecisionActor::Pill,
                ),
                2_000,
            );
    ConversationSummaries::record(
        metadata.as_ref(),
        &source,
        old_summary,
        "default",
        Some("person"),
    )
    .await
    .unwrap();
    let late = service
        .explain_decision(caller("explain-late"), None, old_ask_id, "Too late".into())
        .await;
    assert!(
        matches!(late, Err(ConversationError::ExplainWindowExpired)),
        "expected ExplainWindowExpired past {EXPLAIN_WINDOW_MS}ms, got {late:?}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn spec_dovr_002_overview_recent_orders_late_settled_ask_first_in_sqlite() {
    use crate::application::{ConversationSummaries, DecisionRecentActor, MAX_OVERVIEW_RECENT};
    use nessa_session_view::domain::ConversationSummary;
    use nessa_session_view::view::{AskUndo, DecisionActor, OwnerAsk, OwnerAskChoice, Settlement};

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, metadata) = fixture(&root, provider.clone());
    let first_chat = id();
    let other_chat = id();
    opened(&service, &provider, &first_chat).await;
    settled_send(&service, &first_chat, "first-turn", "start").await;
    opened(&service, &provider, &other_chat).await;
    settled_send(&service, &other_chat, "other-turn", "start").await;

    let now_ms = service.inner.clock.unix_milliseconds();
    let base_ms = now_ms.saturating_sub(200_000);
    let make_ask = |ask_id: String, question: String, asked_at_ms: u64| OwnerAsk {
        assumptions: Vec::new(),
        ask_id,
        question,
        choices: vec![
            OwnerAskChoice {
                label: "Ship Friday".into(),
                consequence: "Fastest.".into(),
                undo: Some(AskUndo::Easy),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
            },
            OwnerAskChoice {
                label: "Monday instead".into(),
                consequence: "Safer.".into(),
                undo: Some(AskUndo::Easy),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
            },
        ],
        recommended: 0,
        reason: "Fastest".into(),
        asked_at_ms,
        shown_at_ms: Some(asked_at_ms),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };

    let ask_1_id = format!("{:032x}", 1_u32);
    let ask_1 = make_ask(ask_1_id.clone(), "Oldest ask settled last?".into(), base_ms);
    record_ask(&service, metadata.as_ref(), &first_chat, &ask_1).await;

    for index in 2..=21_u32 {
        let ask_id = format!("{index:032x}");
        let asked_at_ms = base_ms + u64::from(index) * 1_000;
        let settled_at_ms = asked_at_ms + 500;
        let ask = make_ask(ask_id.clone(), format!("Newer ask {index}?"), asked_at_ms);
        let summary = ConversationSummary::after_asking(None, ask).answering(
            Some(&ask_id),
            "Ship Friday",
            Settlement::decided(DecisionActor::Pill),
            settled_at_ms,
        );
        ConversationSummaries::record(
            metadata.as_ref(),
            &other_chat,
            summary,
            "default",
            Some("person"),
        )
        .await
        .unwrap();
    }

    service
        .submit(
            first_chat.clone(),
            caller("settle-oldest"),
            "settle-oldest".into(),
            SubmittedMessage {
                expected_ask_id: Some(ask_1_id.clone()),
                ..message("Monday instead")
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();

    service
        .explain_decision(
            caller("explain-oldest"),
            Some(first_chat.clone()),
            ask_1_id.clone(),
            "Keep Fridays quiet".into(),
        )
        .await
        .unwrap();

    let overview = service
        .decision_overview(caller("overview-after-late-settle"), None)
        .await
        .unwrap();
    assert_eq!(overview.totals.decided, 21);
    assert_eq!(overview.recent.len(), MAX_OVERVIEW_RECENT);
    assert!(overview.truncated);
    assert_eq!(overview.recent[0].ask_id, ask_1_id);
    assert_eq!(overview.recent[0].by, DecisionRecentActor::You);
    assert_eq!(overview.recent[0].answer, "Monday instead");
    assert!(overview.recent[0].against);
    assert_eq!(
        overview.recent[0].taught.as_deref(),
        Some("Said \u{201C}Keep Fridays quiet\u{201D}")
    );
    let mut expected_ids = vec![ask_1_id];
    for index in (3..=21_u32).rev() {
        expected_ids.push(format!("{index:032x}"));
    }
    let actual_ids: Vec<String> = overview.recent.iter().map(|r| r.ask_id.clone()).collect();
    assert_eq!(actual_ids, expected_ids);
}

#[cfg(unix)]
struct FailingChannelLookupStore {
    inner: Arc<crate::infrastructure::LocalChannelStore>,
    fail_channel_of: Arc<AtomicBool>,
    fail_list: Arc<AtomicBool>,
}

#[cfg(unix)]
impl crate::application::ChannelStore for FailingChannelLookupStore {
    fn create(
        &self,
        channel: crate::domain::Channel,
    ) -> ConversationFuture<'_, crate::domain::Channel> {
        self.inner.create(channel)
    }

    fn by_request(
        &self,
        owner: &nessa_auth::domain::Owner,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::domain::Channel>> {
        self.inner.by_request(owner, request_id)
    }

    fn list(
        &self,
        owner: &nessa_auth::domain::Owner,
    ) -> ConversationFuture<'_, Vec<crate::domain::Channel>> {
        if self.fail_list.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        self.inner.list(owner)
    }

    fn get(
        &self,
        id: &crate::domain::ChannelId,
    ) -> ConversationFuture<'_, Option<crate::domain::Channel>> {
        self.inner.get(id)
    }

    fn place(
        &self,
        conversation: &ConversationId,
        channel: &crate::domain::ChannelId,
    ) -> ConversationFuture<'_, ()> {
        self.inner.place(conversation, channel)
    }

    fn channel_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::domain::ChannelId>> {
        if self.fail_channel_of.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        self.inner.channel_of(conversation)
    }

    fn channels_of(
        &self,
        conversations: Vec<ConversationId>,
    ) -> ConversationFuture<'_, std::collections::HashMap<ConversationId, crate::domain::ChannelId>>
    {
        self.inner.channels_of(conversations)
    }

    fn forget(&self, conversation: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.forget(conversation)
    }

    fn remove(&self, channel: &crate::domain::ChannelId) -> ConversationFuture<'_, bool> {
        self.inner.remove(channel)
    }

    fn set_defaults(
        &self,
        channel: &crate::domain::ChannelId,
        agent: nessa_types::agents::AgentId,
        model: nessa_session_view::domain::ConversationModelId,
    ) -> ConversationFuture<'_, Option<crate::domain::Channel>> {
        self.inner.set_defaults(channel, agent, model)
    }

    fn set_coordinator_on(
        &self,
        channel: &crate::domain::ChannelId,
        on: bool,
    ) -> ConversationFuture<'_, Option<crate::domain::Channel>> {
        self.inner.set_coordinator_on(channel, on)
    }

    fn default_coordinator(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
    ) -> ConversationFuture<'_, crate::domain::DefaultCoordinator> {
        if self.fail_list.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        self.inner.default_coordinator(organization, owner)
    }

    fn set_default_coordinator_on(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        on: bool,
    ) -> ConversationFuture<'_, crate::domain::DefaultCoordinator> {
        self.inner
            .set_default_coordinator_on(organization, owner, on)
    }

    fn default_coordinator_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<(OrganizationId, PrincipalId)>> {
        self.inner.default_coordinator_of(conversation)
    }

    fn channel_place(
        &self,
        owner: &nessa_auth::domain::Owner,
        channel: &crate::domain::ChannelId,
    ) -> ConversationFuture<'_, crate::domain::ChannelPlace> {
        self.inner.channel_place(owner, channel)
    }

    fn channel_places(
        &self,
        owner: &nessa_auth::domain::Owner,
    ) -> ConversationFuture<
        '_,
        std::collections::HashMap<crate::domain::ChannelId, crate::domain::ChannelPlace>,
    > {
        if self.fail_list.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        self.inner.channel_places(owner)
    }

    fn set_channel_place(
        &self,
        owner: &nessa_auth::domain::Owner,
        channel: &crate::domain::ChannelId,
        expected_version: u64,
        home: Option<crate::domain::ChannelTwin>,
    ) -> ConversationFuture<'_, crate::application::PlaceWrite> {
        self.inner
            .set_channel_place(owner, channel, expected_version, home)
    }

    fn is_home_box(&self, box_id: &crate::domain::PlaceBox) -> ConversationFuture<'_, bool> {
        self.inner.is_home_box(box_id)
    }

    fn transfer(
        &self,
        channel: &crate::domain::ChannelId,
        transfer: &crate::application::OwnerTransfer,
        moving: &nessa_auth::application::owner_moves::OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.inner.transfer(channel, transfer, moving)
    }

    fn conversations_in(
        &self,
        channel: &crate::domain::ChannelId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.conversations_in(channel)
    }
}

#[cfg(unix)]
async fn channel_lookup_harness() -> (
    tempfile::TempDir,
    Arc<ProviderFactory>,
    ConversationService,
    Arc<LocalConversationStore>,
    crate::domain::Channel,
    Arc<AtomicBool>,
    ConversationId,
    ConversationId,
) {
    use crate::application::ChannelStore;
    use crate::domain::{
        Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes,
        ChannelParts, ChannelPath, ChannelResources,
    };
    use crate::infrastructure::{LocalChannelFolders, LocalChannelStore};
    use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
    use nessa_types::agents::AgentId;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, metadata) = fixture(&root, provider.clone());
    let channel_store = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
    let fail_channel_of = Arc::new(AtomicBool::new(false));
    let failing_store = Arc::new(FailingChannelLookupStore {
        inner: channel_store.clone(),
        fail_channel_of: fail_channel_of.clone(),
        fail_list: Arc::new(AtomicBool::new(false)),
    });
    let channel_dir = directory.path().join("project-folder");
    std::fs::create_dir_all(&channel_dir).unwrap();
    let channel = Channel::new(
        ChannelId::from_random([42; 10]),
        caller("channel").owner(),
        ChannelParts {
            name: ChannelName::new("Payments").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(channel_dir).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-sonnet-5").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "channel-lookup-fixture".into(),
        10_000,
    )
    .unwrap();
    channel_store.create(channel.clone()).await.unwrap();
    service.bind_channels(
        failing_store,
        Arc::new(LocalChannelFolders::with_system(&root, None, vec![]).unwrap()),
    );

    let channel_chat = id();
    opened(&service, &provider, &channel_chat).await;
    channel_store
        .place(&channel_chat, channel.id())
        .await
        .unwrap();

    let default_chat = id();
    opened(&service, &provider, &default_chat).await;

    (
        directory,
        provider,
        service,
        metadata,
        channel,
        fail_channel_of,
        channel_chat,
        default_chat,
    )
}

#[cfg(unix)]
fn sample_channel_lookup_ask(ask_id: &str) -> nessa_session_view::view::OwnerAsk {
    use nessa_session_view::view::{AskUndo, OwnerAsk, OwnerAskChoice};
    OwnerAsk {
        assumptions: Vec::new(),
        ask_id: ask_id.to_owned(),
        question: "Ship the payments patch?".into(),
        choices: vec![
            OwnerAskChoice {
                label: "Ship".into(),
                consequence: "Rolls out now.".into(),
                undo: Some(AskUndo::Easy),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
            },
            OwnerAskChoice {
                label: "Hold".into(),
                consequence: "Waits for review.".into(),
                undo: Some(AskUndo::Easy),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
            },
        ],
        recommended: 0,
        reason: "Checks passed.".into(),
        asked_at_ms: 100_000,
        shown_at_ms: Some(100_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: None,
        background: None,
        steps: Vec::new(),
        asked_of: Some("person".into()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    }
}

#[cfg(unix)]
#[tokio::test]
async fn decision_ask_owner_propagates_channel_lookup_failure_without_default_fallback() {
    use crate::application::ConversationSummaries;
    use crate::domain::ChannelId;

    let (_dir, _provider, service, metadata, channel, fail_channel_of, channel_chat, _default_chat) =
        channel_lookup_harness().await;
    let person = caller("ask-owner");
    let ask = sample_channel_lookup_ask("aaaa1111111111111111111111111111");

    fail_channel_of.store(true, Ordering::SeqCst);
    let err = service
        .ask_owner(&channel_chat, &person.principal_id, ask.clone())
        .await;
    assert!(
        matches!(err, Err(ConversationError::Metadata)),
        "expected Metadata error when channel_of fails, got {err:?}"
    );
    assert!(
        ConversationSummaries::decision_by_ask(metadata.as_ref(), None, &ask.ask_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap()
    .is_empty());
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(channel.id().as_str()),
    )
    .await
    .unwrap()
    .is_empty());
    assert!(
        ConversationSummaries::load(metadata.as_ref(), &channel_chat)
            .await
            .unwrap()
            .and_then(|summary| summary.ask().cloned())
            .is_none()
    );

    fail_channel_of.store(false, Ordering::SeqCst);
    service
        .ask_owner(&channel_chat, &person.principal_id, ask.clone())
        .await
        .unwrap();
    let row =
        ConversationSummaries::decision_by_ask(metadata.as_ref(), Some(&channel_chat), &ask.ask_id)
            .await
            .unwrap()
            .expect("decision row persisted after channel lookup recovers");
    assert_eq!(row.project_id, channel.id().as_str());
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap()
    .is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn decision_record_summary_and_withdraw_propagate_channel_lookup_failure() {
    use crate::application::ConversationSummaries;
    use crate::domain::ChannelId;
    use nessa_session_view::domain::ConversationSummary;
    use nessa_session_view::view::{DecisionActor, OwnerDecisionOutcome, Settlement};

    let (_dir, _provider, service, metadata, channel, fail_channel_of, channel_chat, _default_chat) =
        channel_lookup_harness().await;
    let person = caller("settle-and-withdraw");

    let settled_ask = sample_channel_lookup_ask("bbbb2222222222222222222222222222");
    let settled_summary = ConversationSummary::after_asking(None, settled_ask.clone()).answering(
        Some(&settled_ask.ask_id),
        "Ship",
        Settlement::decided(DecisionActor::Pill),
        200_000,
    );

    fail_channel_of.store(true, Ordering::SeqCst);
    let record_err = service
        .record_summary(&channel_chat, settled_summary.clone(), Some("person"))
        .await;
    assert!(
        matches!(record_err, Err(ConversationError::Metadata)),
        "expected Metadata error from record_summary when channel_of fails, got {record_err:?}"
    );
    assert!(
        ConversationSummaries::decision_by_ask(metadata.as_ref(), None, &settled_ask.ask_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap()
    .is_empty());

    fail_channel_of.store(false, Ordering::SeqCst);
    service
        .record_summary(&channel_chat, settled_summary, Some("person"))
        .await
        .unwrap();
    let settled_row = ConversationSummaries::decision_by_ask(
        metadata.as_ref(),
        Some(&channel_chat),
        &settled_ask.ask_id,
    )
    .await
    .unwrap()
    .expect("settled row written with real channel project_id");
    assert_eq!(settled_row.project_id, channel.id().as_str());
    assert!(matches!(
        settled_row.outcome,
        Some(OwnerDecisionOutcome::Decided { .. })
    ));

    let withdraw_ask = sample_channel_lookup_ask("cccc3333333333333333333333333333");
    service
        .ask_owner(&channel_chat, &person.principal_id, withdraw_ask.clone())
        .await
        .unwrap();

    fail_channel_of.store(true, Ordering::SeqCst);
    let withdraw_err = service.withdraw_asks_of(&channel_chat, "person").await;
    assert!(
        matches!(withdraw_err, Err(ConversationError::Metadata)),
        "expected Metadata error from withdraw_asks_of when channel_of fails, got {withdraw_err:?}"
    );
    let still_open = ConversationSummaries::load(metadata.as_ref(), &channel_chat)
        .await
        .unwrap()
        .expect("summary still present");
    assert_eq!(
        still_open.ask().map(|ask| ask.ask_id.as_str()),
        Some(withdraw_ask.ask_id.as_str())
    );
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap()
    .is_empty());

    fail_channel_of.store(false, Ordering::SeqCst);
    service
        .withdraw_asks_of(&channel_chat, "person")
        .await
        .unwrap();
    let withdrawn_row = ConversationSummaries::decision_by_ask(
        metadata.as_ref(),
        Some(&channel_chat),
        &withdraw_ask.ask_id,
    )
    .await
    .unwrap()
    .expect("withdrawn row written with real channel project_id");
    assert_eq!(withdrawn_row.project_id, channel.id().as_str());
    assert!(matches!(
        withdrawn_row.outcome,
        Some(OwnerDecisionOutcome::Withdrawn { .. })
    ));
    assert!(ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap()
    .is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn decision_archive_and_rename_propagate_channel_lookup_failure() {
    use crate::application::ConversationSummaries;
    use nessa_session_view::domain::ConversationTitle;

    let (
        _dir,
        _provider,
        service,
        metadata,
        _channel,
        fail_channel_of,
        channel_chat,
        _default_chat,
    ) = channel_lookup_harness().await;
    settled_send(&service, &channel_chat, "first-turn", "hello").await;
    let renamed = ConversationTitle::new("Payments release").unwrap();

    fail_channel_of.store(true, Ordering::SeqCst);
    let archive_err = service
        .archive(channel_chat.clone(), caller("archive-fail"), true)
        .await;
    assert!(
        matches!(archive_err, Err(ConversationError::Metadata)),
        "expected Metadata error from archive when channel_of fails, got {archive_err:?}"
    );
    let rename_err = service
        .rename(channel_chat.clone(), caller("rename-fail"), renamed.clone())
        .await;
    assert!(
        matches!(rename_err, Err(ConversationError::Metadata)),
        "expected Metadata error from rename when channel_of fails, got {rename_err:?}"
    );
    let unchanged = ConversationSummaries::load(metadata.as_ref(), &channel_chat)
        .await
        .unwrap()
        .expect("summary exists");
    assert!(!unchanged.archived());
    assert_ne!(unchanged.title(), Some(&renamed));

    fail_channel_of.store(false, Ordering::SeqCst);
    assert!(service
        .archive(channel_chat.clone(), caller("archive-ok"), true)
        .await
        .unwrap());
    assert!(service
        .rename(channel_chat.clone(), caller("rename-ok"), renamed.clone())
        .await
        .unwrap());
    let updated = ConversationSummaries::load(metadata.as_ref(), &channel_chat)
        .await
        .unwrap()
        .expect("summary updated");
    assert!(updated.archived());
    assert_eq!(updated.title(), Some(&renamed));
}

#[cfg(unix)]
#[tokio::test]
async fn decision_default_channel_ok_none_records_default_project_id() {
    use crate::application::ConversationSummaries;
    use crate::domain::ChannelId;

    let (
        _dir,
        _provider,
        service,
        metadata,
        _channel,
        _fail_channel_of,
        _channel_chat,
        default_chat,
    ) = channel_lookup_harness().await;
    let person = caller("default-ask");
    let ask = sample_channel_lookup_ask("dddd4444444444444444444444444444");

    service
        .ask_owner(&default_chat, &person.principal_id, ask.clone())
        .await
        .unwrap();
    let row =
        ConversationSummaries::decision_by_ask(metadata.as_ref(), Some(&default_chat), &ask.ask_id)
            .await
            .unwrap()
            .expect("default channel ask persisted");
    assert_eq!(row.project_id, ChannelId::DEFAULT);
    let default_rows = ConversationSummaries::decision_log_all(
        metadata.as_ref(),
        &person.organization_id,
        &person.principal_id,
        Some(ChannelId::DEFAULT),
    )
    .await
    .unwrap();
    assert_eq!(default_rows.len(), 1);
    assert_eq!(default_rows[0].ask.ask_id, ask.ask_id);
}

#[cfg(unix)]
#[tokio::test]
async fn decision_overview_propagates_channel_store_failure_without_dropping_project_filter() {
    use crate::application::ChannelStore;
    use crate::domain::{
        Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes,
        ChannelParts, ChannelPath, ChannelResources,
    };
    use crate::infrastructure::{LocalChannelFolders, LocalChannelStore};
    use nessa_session_view::domain::{
        ConversationApprovalMode, ConversationModelId, ConversationSummary,
    };
    use nessa_session_view::view::{DecisionActor, Settlement};
    use nessa_types::agents::AgentId;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, _storage, _metadata) = fixture(&root, provider.clone());
    let channel_store = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
    let fail_list = Arc::new(AtomicBool::new(false));
    let failing_store = Arc::new(FailingChannelLookupStore {
        inner: channel_store.clone(),
        fail_channel_of: Arc::new(AtomicBool::new(false)),
        fail_list: fail_list.clone(),
    });

    let payments_dir = directory.path().join("payments-folder");
    let billing_dir = directory.path().join("billing-folder");
    std::fs::create_dir_all(&payments_dir).unwrap();
    std::fs::create_dir_all(&billing_dir).unwrap();
    let owner = caller("overview-setup").owner();
    let payments = Channel::new(
        ChannelId::from_random([51; 10]),
        owner.clone(),
        ChannelParts {
            name: ChannelName::new("Payments").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(payments_dir).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-sonnet-5").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "overview-payments".into(),
        10_000,
    )
    .unwrap();
    let billing = Channel::new(
        ChannelId::from_random([52; 10]),
        owner,
        ChannelParts {
            name: ChannelName::new("Billing").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(billing_dir).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-sonnet-5").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "overview-billing".into(),
        10_001,
    )
    .unwrap();
    channel_store.create(payments.clone()).await.unwrap();
    channel_store.create(billing.clone()).await.unwrap();
    service.bind_channels(
        failing_store,
        Arc::new(LocalChannelFolders::with_system(&root, None, vec![]).unwrap()),
    );

    let billing_chat = id();
    opened(&service, &provider, &billing_chat).await;
    channel_store
        .place(&billing_chat, billing.id())
        .await
        .unwrap();

    let billing_ask = sample_channel_lookup_ask("eeee5555555555555555555555555555");
    let settled_summary = ConversationSummary::after_asking(None, billing_ask.clone()).answering(
        Some(&billing_ask.ask_id),
        "Ship",
        Settlement::decided(DecisionActor::Pill),
        service.inner.clock.unix_milliseconds(),
    );
    service
        .record_summary(&billing_chat, settled_summary, Some("person"))
        .await
        .unwrap();

    fail_list.store(true, Ordering::SeqCst);
    let filtered_err = service
        .decision_overview(
            caller("overview-filtered-fail"),
            Some(payments.id().as_str().to_owned()),
        )
        .await;
    assert!(
        matches!(filtered_err, Err(ConversationError::Metadata)),
        "expected Metadata error for filtered decision_overview when channel listing fails, got {filtered_err:?}"
    );
    let unfiltered_err = service
        .decision_overview(caller("overview-unfiltered-fail"), None)
        .await;
    assert!(
        matches!(unfiltered_err, Err(ConversationError::Metadata)),
        "expected Metadata error for unfiltered decision_overview when channel listing fails, got {unfiltered_err:?}"
    );

    fail_list.store(false, Ordering::SeqCst);
    let overview = service
        .decision_overview(
            caller("overview-filtered-ok"),
            Some(payments.id().as_str().to_owned()),
        )
        .await
        .unwrap();
    assert_eq!(overview.project_id.as_deref(), Some(payments.id().as_str()));
    assert_eq!(overview.totals.decided, 0);
    assert_eq!(overview.totals.by_you, 0);
    assert!(overview.recent.is_empty());
    let payments_summary = overview
        .projects
        .iter()
        .find(|project| project.project_id == payments.id().as_str())
        .expect("payments project present");
    assert_eq!(payments_summary.name, "Payments");
    assert_eq!(payments_summary.totals.decided, 0);
    let billing_summary = overview
        .projects
        .iter()
        .find(|project| project.project_id == billing.id().as_str())
        .expect("billing project present");
    assert_eq!(billing_summary.name, "Billing");
    assert_eq!(billing_summary.totals.decided, 1);
}
