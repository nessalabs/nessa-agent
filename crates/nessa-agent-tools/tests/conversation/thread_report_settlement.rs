use super::*;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::commands::MutationFailure;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorageLease, StorageFuture,
};
use nessa_conversation::application::ThreadReportStore;
use nessa_conversation_stores::infrastructure::{DurableAgentToolAudit, LocalThreadReports};

async fn settled_reports(store: &LocalThreadReports) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !store.pending().await.unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("settled parent report releases its durable row");
}

type HeldEnd = Arc<Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>>;

struct HeldEndStorage {
    inner: Arc<RecordStorage>,
    held: HeldEnd,
}

impl SessionStorage for HeldEndStorage {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }

    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            let inner = SessionStorage::open(self.inner.as_ref(), id).await?;
            let held = self.held.clone();
            Ok(Box::new(HeldEndLease { inner, held }) as Box<dyn SessionStorageLease>)
        })
    }

    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async move {
            let inner = self.inner.open_existing(id).await?;
            let held = self.held.clone();
            Ok(inner.map(|inner| Box::new(HeldEndLease { inner, held }) as _))
        })
    }
}

struct HeldEndLease {
    inner: Box<dyn SessionStorageLease>,
    held: HeldEnd,
}

impl SessionStorageLease for HeldEndLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }

    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            let ends = units.iter().flat_map(|unit| unit.changes()).any(|change| {
                matches!(change, SessionChange::SchedulingTransition { event, .. }
                    if event.stage == InvocationStage::Settled)
            });
            let held = ends.then(|| self.held.lock().unwrap().take()).flatten();
            if let Some((entered, release)) = held {
                entered.send(()).unwrap();
                let _ = release.await;
            }
            self.inner.save_changes(binding, units).await
        })
    }

    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_report_waits_until_the_turns_end_is_saved() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    nessa_local_storage::create_directory(&root).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let held = HeldEnd::default();
    let store = Arc::new(LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap());
    let (service, storage, metadata) = fixture_saving_through_with_wiring(
        &root,
        provider.clone(),
        nessa_conversation_stores::infrastructure::in_process_environment().into(),
        nessa_conversation_stores::conversation_test_support::access_policy(),
        ProviderSessionErasers::default(),
        |inner| {
            Arc::new(HeldEndStorage {
                inner,
                held: held.clone(),
            })
        },
        |storage| ConversationWiring {
            commands: Some(storage.clone()),
            thread_reports: Some(store.clone()),
            ..ConversationWiring::default()
        },
    );
    let parent = id();
    let child = id();
    opened(&service, &provider, &parent).await;
    opened(&service, &provider, &child).await;
    let (entered, ending) = oneshot::channel();
    let (release, end) = oneshot::channel();
    let live = service
        .test_resolve_agent(&child, &caller("probe"))
        .await
        .unwrap();
    *held.lock().unwrap() = Some((entered, end));
    assert_eq!(
        service
            .report_thread_turn(
                child.clone(),
                "slow".into(),
                ThreadReport {
                    parent: parent.clone(),
                    caller: caller("report-probe"),
                    execution: "slow-report".into()
                }
            )
            .await,
        ReportRegistration::Registered
    );
    send(&service, &child, "slow", "synthetic").await;
    tokio::time::timeout(Duration::from_secs(5), ending)
        .await
        .unwrap()
        .unwrap();
    tokio::time::sleep(Duration::from_secs(8)).await;
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let snapshot = live.session().snapshot().await.unwrap();
            let record = snapshot
                .invocations
                .iter()
                .find(|r| r.request.execution_id.as_str() == "slow")
                .unwrap();
            if record.scheduling.last().map(|e| e.stage) == Some(InvocationStage::Settled) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(2), reports_in(&service, &parent, 1)).await;
    let parent_live = service
        .test_resolve_agent(&parent, &caller("probe"))
        .await
        .unwrap();
    let snapshot = parent_live.session().snapshot().await.unwrap();
    let reports = snapshot
        .invocations
        .iter()
        .filter(|r| {
            r.request
                .user_message
                .text_str()
                .starts_with("[Thread report]")
        })
        .count();
    let pending = store.pending().await.unwrap().len();
    eprintln!(
        "slow settled: parent_reports={reports}, durable_pending={pending}, in_memory_pending={}",
        service.test_waiting_thread_reports()
    );
    service.forget_thread_report(&child, "slow-report").await;
    drop(parent_live);
    drop(live);
    retire(service, storage, metadata).await;
    assert_eq!(
        reports, 1,
        "a completed turn must report after slow settlement"
    );
}

#[tokio::test]
async fn failed_send_cleanup_for_another_child_preserves_the_saved_report() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    nessa_local_storage::create_directory(&root).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let store = Arc::new(LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap());
    let (service, storage, metadata) =
        fixture_with_wiring(&root, provider.clone(), |storage| ConversationWiring {
            commands: Some(storage.clone()),
            thread_reports: Some(store.clone()),
            ..ConversationWiring::default()
        });
    let parent = id();
    let child = id();
    let other = id();
    opened(&service, &provider, &parent).await;
    opened(&service, &provider, &child).await;
    opened(&service, &provider, &other).await;
    let release = hold_turn(&service, &provider, &child, "ahead").await;
    let report = ThreadReport {
        parent,
        caller: caller("report-binding-action"),
        execution: "report-binding".into(),
    };
    assert_eq!(
        service
            .report_thread_turn(child.clone(), "work".into(), report.clone())
            .await,
        ReportRegistration::Registered
    );
    service
        .submit_command(
            storage.clone(),
            child.clone(),
            caller("send-binding"),
            Initiation::owner(),
            false,
            "work".into(),
            message("synthetic"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(store.pending().await.unwrap().len(), 1);
    service
        .report_thread_turn(other.clone(), "work".into(), report)
        .await;
    let refused = service
        .submit_command(
            storage.clone(),
            other.clone(),
            caller("send-binding"),
            Initiation::owner(),
            false,
            "work".into(),
            message("synthetic"),
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(refused, Err(MutationFailure::Conflict)),
        "changed target must produce typed conflict"
    );
    service
        .settle_failed_thread_report(other, "work", "report-binding", &caller("send-binding"))
        .await;
    let pending = store.pending().await.unwrap().len();
    eprintln!(
        "private conflicting target: durable_pending={pending}, in_memory_pending={}",
        service.test_waiting_thread_reports()
    );
    service.forget_thread_report(&child, "report-binding").await;
    drop(release);
    retire(service, storage, metadata).await;
    assert_eq!(
        pending, 1,
        "conflicting retry must preserve original durable report"
    );
}

#[tokio::test]
async fn a_pending_mcp_report_survives_a_conflicting_target_retry() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    nessa_local_storage::create_directory(&root).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let store = Arc::new(LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap());
    let (service, storage, metadata) =
        fixture_with_wiring(&root, provider.clone(), |storage| ConversationWiring {
            commands: Some(storage.clone()),
            thread_reports: Some(store.clone()),
            agent_tool_audit: Some(Arc::new(
                DurableAgentToolAudit::new(root.join("agent-audit"), Arc::new(TestClock)).unwrap(),
            )),
            ownership: Some(super::super::parent_stop::wiring(&root, true)),
            ..ConversationWiring::default()
        });
    super::super::parent_stop::recover(&service, &root).await;
    let source = id();
    opened(&service, &provider, &source).await;
    let release_source = hold_turn(&service, &provider, &source, "source-turn").await;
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
    let made = |request: &'static str| {
        let service = service.clone();
        let source = source.clone();
        async move {
            let target = id();
            let (_stop, stopped) = tokio::sync::watch::channel(false);
            let admitted = service
                .admit_agent_tool(
                    source,
                    format!("{request}-call"),
                    "create_thread".into(),
                    Some(target.clone()),
                    AgentToolRequest {
                        logical: request.into(),
                        command: request.into(),
                    },
                    stopped,
                )
                .await
                .unwrap();
            service
                .create_owned_thread(admitted, target.clone(), RequestedConversation::default())
                .await
                .unwrap();
            target.to_string()
        }
    };
    let child = made("pending-create-first").await;
    let other = made("pending-create-other").await;
    let child_id = ConversationId::new(&child).unwrap();
    let release_child = hold_turn(&service, &provider, &child_id, "ahead").await;
    let sent = client
        .call(
            "send_message",
            json!({"threadId":child,"message":"work","requestId":"pending-send"}),
        )
        .await;
    assert_eq!(sent["isError"], false, "{sent}");
    assert_eq!(sent["structuredContent"]["reportsBack"], true);
    let before = store.pending().await.unwrap();
    assert_eq!(before.len(), 1);
    let report_id = before[0].report.execution.clone();
    let conflict = client
        .call(
            "send_message",
            json!({"threadId":other,"message":"work","requestId":"pending-send"}),
        )
        .await;
    assert_eq!(
        conflict["structuredContent"]["error"], "request_conflict",
        "{conflict}"
    );
    let remaining = store.pending().await.unwrap();
    let count = remaining.len();
    eprintln!("MCP pending conflicting target: durable_before=1, durable_after={count}, in_memory_pending={}",service.test_waiting_thread_reports());
    assert_eq!(
        count, 1,
        "MCP conflicting retry must preserve the first pending durable row"
    );
    assert_eq!(remaining[0].child, before[0].child);
    assert_eq!(remaining[0].execution, before[0].execution);
    assert_eq!(remaining[0].report.execution, report_id);
    let retried = client
        .call(
            "send_message",
            json!({"threadId":child,"message":"work","requestId":"pending-send"}),
        )
        .await;
    assert_eq!(retried["isError"], false, "{retried}");
    assert_eq!(
        retried["structuredContent"]["executionId"],
        sent["structuredContent"]["executionId"]
    );
    assert_eq!(store.pending().await.unwrap().len(), 1);
    let execution = sent["structuredContent"]["executionId"].as_str().unwrap();
    let stopped = client
        .call(
            "stop_thread",
            json!({"threadId":child,"executionId":execution,"requestId":"pending-stop"}),
        )
        .await;
    assert_eq!(stopped["isError"], false, "{stopped}");
    let reports = reports_in(&service, &source, 1).await;
    assert_eq!(reports.len(), 1);
    assert!(reports[0].contains(": cancelled."), "{}", reports[0]);
    assert!(!provider
        .executions
        .lock()
        .unwrap()
        .iter()
        .any(|ran| ran == execution));
    let retried = client
        .call(
            "send_message",
            json!({"threadId":child,"message":"work","requestId":"pending-send"}),
        )
        .await;
    assert_eq!(retried["isError"], false, "{retried}");
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    assert_eq!(
        store.pending().await.unwrap().len(),
        1,
        "ownership keeps a queued report durable until the parent report turn settles"
    );
    drop(release_source);
    settled_reports(&store).await;
    drop(client);
    drop(grant);
    serving.await.unwrap();
    drop(release_child);
    retire(service, storage, metadata).await;
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while Arc::strong_count(&store) != 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("all old report observers release the store before crash reconstruction");
    assert!(store.save(&before[0]).await.unwrap());
    drop(store);
    let provider = Arc::new(ProviderFactory::default());
    let store = Arc::new(LocalThreadReports::open(&root.join("reports.sqlite3")).unwrap());
    let (service, storage, metadata) =
        fixture_with_wiring(&root, provider, |storage| ConversationWiring {
            commands: Some(storage.clone()),
            thread_reports: Some(store.clone()),
            ..ConversationWiring::default()
        });
    assert_eq!(service.resume_thread_reports().await.unwrap(), 1);
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    settled_reports(&store).await;
    assert_eq!(reports_in(&service, &source, 1).await.len(), 1);
    retire(service, storage, metadata).await;
}
