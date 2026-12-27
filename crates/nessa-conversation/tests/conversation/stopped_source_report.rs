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
use nessa_agent_domain::agent_execution::executions::{ExecutionId, ExecutionOutcome, Initiation};
use nessa_agent_engine::handles::Resume;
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
use std::sync::{
    atomic::{AtomicBool, AtomicUsize},
    Mutex,
};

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
        let admission = service.thread_admission(&parent).await;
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
            .recovery()
            .list()
            .await
            .into_iter()
            .find(|turn| turn.run() == original.as_str())
            .unwrap();
        let (release, gate) = oneshot::channel();
        let before_resume = live.agent.session().snapshot().await.unwrap().invocations;
        *provider.execution_gate.lock().unwrap() = Some(gate);
        let started = provider.execution_started.notified();
        let resumed = live
            .agent
            .acting_as(caller("canonical-resume").actor().unwrap().into())
            .recovery()
            .resume(Resume::new(owed.id()))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), started)
            .await
            .unwrap();
        let history = live.agent.session().snapshot().await.unwrap();
        assert_eq!(
            resumed_turn_id(&history.invocations, &original),
            Some(ExecutionId::new(resumed.run()).unwrap())
        );
        assert_ne!(resumed.run(), original.as_str());
        let successor = resumed.run().to_owned();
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
    assert!(parent_live.agent.recovery().list().await.is_empty());
    let before_later_source = parent_live
        .agent
        .session()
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
    let history = parent_live.agent.session().snapshot().await.unwrap();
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
