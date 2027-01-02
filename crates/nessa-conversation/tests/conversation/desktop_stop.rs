use super::*;
use crate::application::session_key::conversation_session;
use crate::application::ConversationFileLinkAuditRecord;
use crate::application::StopCause;
use crate::application::{
    ConversationAgentFuture, ConversationAgentSource, ConversationFuture, RuntimeReadiness,
    SubmittedFile, SubmittedMessage,
};
use crate::conversation_test_support::{
    mode_agents, AcceptingCreationAudit, AcceptingDeletionAudit, MemoryListing, MemoryRepository,
    MemorySummaries, ProviderFactory, RecordingModeExecutionAudit, TestClock, DELETION_BUDGETS,
};
use nessa_agent_engine::handles::CloseError;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_session_store::InMemoryStorage;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::ConversationMessageStatus;
use nessa_session_view::view::ConversationView;
use nessa_session_view::view::SubmissionReceipt;
use nessa_types::agents::AgentId;
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex as StdMutex;
use std::task::Poll;
use std::time::Duration;
use tokio::sync::oneshot;
use uuid::Uuid;

const BOUND: Duration = Duration::from_secs(5);

#[derive(Default)]
struct HeldFileLinkAudit {
    entered: Notify,
    release: StdMutex<Option<oneshot::Receiver<()>>>,
    recorded: AtomicUsize,
}
impl ConversationFileLinkAudit for HeldFileLinkAudit {
    fn record(&self, _record: ConversationFileLinkAuditRecord) -> ConversationFuture<'_, ()> {
        self.recorded.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            let gate = self.release.lock().unwrap().take();
            self.entered.notify_one();
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            Ok(())
        })
    }
}

#[derive(Default)]
struct ReopeningReadiness {
    entered: Notify,
    release: StdMutex<Option<oneshot::Receiver<()>>>,
}
impl RuntimeReadiness for ReopeningReadiness {
    fn wait(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let gate = self.release.lock().unwrap().take();
            if let Some(gate) = gate {
                self.entered.notify_one();
                let _ = gate.await;
            }
        })
    }
}

struct ReadinessAgents {
    agents: ConversationAgents,
    readiness: Arc<ReopeningReadiness>,
}
impl ConversationAgentSource for ReadinessAgents {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        Box::pin(async move {
            let mut configured = self.agents.source.resolve(agent).await?;
            if let Some(configured) = configured.as_mut() {
                configured.readiness = Some(self.readiness.clone());
            }
            Ok(configured)
        })
    }
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(async move {
            let mut configured = self.agents.source.resolve_for(agent, model, mode).await?;
            if let Some(configured) = configured.as_mut() {
                configured.readiness = Some(self.readiness.clone());
            }
            Ok(configured)
        })
    }
}

struct Fixture {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    audit: Arc<HeldFileLinkAudit>,
    storage: Arc<InMemoryStorage>,
    id: ConversationId,
}

impl Fixture {
    async fn new(stop: Duration) -> Self {
        Self::with_readiness(stop, None).await
    }

    async fn with_readiness(stop: Duration, readiness: Option<Arc<ReopeningReadiness>>) -> Self {
        let provider = Arc::new(ProviderFactory::default());
        let repository = Arc::new(MemoryRepository::default());
        let summaries = Arc::new(MemorySummaries::default());
        let audit = Arc::new(HeldFileLinkAudit::default());
        let storage = Arc::new(InMemoryStorage::new());
        let mut agents = mode_agents(
            provider.clone(),
            Arc::new(RecordingModeExecutionAudit::default()),
        );
        if let Some(readiness) = readiness {
            agents.source = Arc::new(ReadinessAgents {
                agents: agents.clone(),
                readiness,
            });
        }
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents,
                storage: storage.clone(),
                metadata: repository.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                turn_origin_audit: Arc::new(
                    crate::conversation_test_support::RecordingTurnOriginAudit::default(),
                ),
                file_link_audit: audit.clone(),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(MemoryListing {
                    repository,
                    summaries,
                }),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: ConversationDeletionBudgets {
                    stop,
                    ..DELETION_BUDGETS
                },
                environment: crate::infrastructure::in_process_environment().into(),
                message_commit_clock: Arc::new(
                    nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
                clock: Arc::new(TestClock),
            },
            ConversationLimits::default(),
            None,
        )
        .unwrap();
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        Self {
            service,
            provider,
            audit,
            storage,
            id,
        }
    }

    fn send(
        &self,
        action: &str,
        text: &str,
        file: bool,
    ) -> JoinHandle<Result<SubmissionReceipt, ConversationError>> {
        let service = self.service.clone();
        let id = self.id.clone();
        let action = action.to_owned();
        let text = text.to_owned();
        tokio::spawn(async move {
            service
                .submit(
                    id,
                    caller(&action),
                    action.clone(),
                    SubmittedMessage {
                        person_words: Vec::new(),
                        returns_ask: false,
                        follow_up_of: None,
                        expected_ask_id: None,
                        expected_selection: None,
                        sent_from: None,
                        voice_grant_id: None,
                        uploads: Vec::new(),
                        text,
                        images: Vec::new(),
                        files: if file {
                            vec![SubmittedFile {
                                path: "/tmp/notes.md".into(),
                            }]
                        } else {
                            Vec::new()
                        },
                        artifact: None,
                        press: None,
                        screen: None,
                    },
                    SubmissionMode::Queue,
                )
                .await
        })
    }

    fn stop(&self) -> JoinHandle<Result<(), ConversationError>> {
        let service = self.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    }

    async fn live(&self) -> Arc<LiveConversation> {
        let slot = self
            .service
            .inner
            .conversations
            .lock()
            .await
            .get(&self.id)
            .cloned()
            .expect("a live conversation");
        let live = self.service.wait_for_slot(&self.id, slot).await.unwrap();
        let _ = live.join_attachment_owner().await;
        live
    }

    async fn wait_until_idle(&self, live: &LiveConversation) {
        tokio::time::timeout(BOUND, async {
            while !live.agent.state().unfinished().is_empty() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("the agent is idle before the mode change");
    }

    async fn wait_until_slot_released(&self) {
        tokio::time::timeout(BOUND, async {
            while self
                .service
                .inner
                .conversations
                .lock()
                .await
                .contains_key(&self.id)
            {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("the stop lets the slot go once the close is confirmed");
    }

    async fn stop_meets_submission(&self, stopping: &JoinHandle<Result<(), ConversationError>>) {
        let _ = tokio::time::timeout(Duration::from_millis(500), async {
            while self
                .service
                .inner
                .records
                .mode_changes()
                .holders_and_waiters(&self.id)
                < 2
                && !stopping.is_finished()
            {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await;
    }

    async fn settled(&self) -> Vec<(String, ConversationMessageStatus)> {
        self.wait_for_settled(|| self.service.read(self.id.clone(), caller("read")))
            .await
    }

    async fn settled_committed(&self) -> Vec<(String, ConversationMessageStatus)> {
        tokio::time::timeout(BOUND, async {
            loop {
                let view = match self.committed_view().await {
                    Ok(view) => view,
                    Err(error) => panic!("the conversation stays readable: {error:?}"),
                };
                let in_flight = view.messages.iter().any(|message| {
                    matches!(
                        message.status,
                        ConversationMessageStatus::Queued
                            | ConversationMessageStatus::Running
                            | ConversationMessageStatus::Unresolved
                    )
                });
                if !in_flight {
                    return view
                        .messages
                        .iter()
                        .map(|message| (message.execution_id.clone(), message.status))
                        .collect();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the committed messages reach a terminal status")
    }

    async fn committed_view(&self) -> Result<ConversationView, ConversationError> {
        let committed = self
            .storage
            .read_committed(conversation_session(&self.id))
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok(nessa_projection::retained_view(
            &self.id,
            committed.snapshot(),
            committed.status(),
            Uuid::new_v4(),
        ))
    }

    async fn wait_for_settled<F>(
        &self,
        read: impl Fn() -> F,
    ) -> Vec<(String, ConversationMessageStatus)>
    where
        F: Future<Output = Result<ConversationView, ConversationError>>,
    {
        tokio::time::timeout(BOUND, async {
            loop {
                let view = match read().await {
                    Ok(view) => view,
                    Err(error) => panic!("the conversation stays readable: {error:?}"),
                };
                let settled = view.messages.iter().all(|message| {
                    !matches!(
                        message.status,
                        ConversationMessageStatus::Queued | ConversationMessageStatus::Running
                    )
                });
                if settled {
                    return view
                        .messages
                        .iter()
                        .map(|message| (message.execution_id.clone(), message.status))
                        .collect();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("no message is left admitted and never run, and the conversation opens again")
    }

    async fn admitted(&self, action: &str, text: &str) {
        let submitted = tokio::time::timeout(BOUND, self.send(action, text, false))
            .await
            .expect("a message is admitted")
            .unwrap();
        assert!(submitted.is_ok(), "{action} is admitted: {submitted:?}");
    }

    async fn still_usable(&self) {
        self.admitted("afterwards", "Afterwards").await;
        let settled = self.settled().await;
        assert!(
            settled.iter().any(|(id, status)| id == "afterwards"
                && *status == ConversationMessageStatus::Completed),
            "a later message runs: {settled:?}"
        );
    }
}

fn caller(action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_during_a_desktop_stop_is_refused_and_the_next_opens_again() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let stopping = fixture.stop();
    tokio::time::timeout(BOUND, async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop reaches the agent's close");
    assert!(matches!(
        tokio::time::timeout(
            BOUND,
            fixture.service.read(fixture.id.clone(), caller("read")),
        )
        .await
        .expect("a read does not wait for the close"),
        Err(ConversationError::Closed)
    ));
    assert!(matches!(
        fixture
            .send("during-stop", "During the stop", true)
            .await
            .unwrap(),
        Err(ConversationError::Closed)
    ));
    assert_eq!(
        fixture.audit.recorded.load(Ordering::SeqCst),
        0,
        "nothing is recorded for a refused send"
    );
    release_close.send(()).unwrap();
    stopping.await.unwrap().unwrap();
    fixture.still_usable().await;
    assert_eq!(
        fixture.provider.open_calls.load(Ordering::SeqCst),
        2,
        "the next send opened the conversation again"
    );
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_owner_marked_as_stopping_is_handed_no_message() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    let slot = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .get(&fixture.id)
        .cloned()
        .unwrap();
    slot.stopping.store(true, Ordering::SeqCst);
    drop(slot);
    assert!(matches!(
        fixture
            .send("marked", "To a marked owner", true)
            .await
            .unwrap(),
        Err(ConversationError::Closed)
    ));
    assert_eq!(fixture.audit.recorded.load(Ordering::SeqCst), 0);
    assert!(fixture.provider.executions.lock().unwrap().is_empty());
    assert!(matches!(
        fixture
            .service
            .read(fixture.id.clone(), caller("read"))
            .await,
        Err(ConversationError::Closed)
    ));
    assert!(fixture.settled_committed().await.is_empty());
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_waits_for_a_message_past_the_gateway_s_checks() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    let (release, gate) = oneshot::channel();
    *fixture.audit.release.lock().unwrap() = Some(gate);
    let sending = fixture.send("past-checks", "Past the checks", true);
    fixture.audit.entered.notified().await;
    let stopping = fixture.stop();
    fixture.stop_meets_submission(&stopping).await;
    release.send(()).unwrap();
    sending.await.unwrap().unwrap();
    stopping.await.unwrap().unwrap();
    let settled = fixture.settled().await;
    assert!(
        matches!(
            settled.as_slice(),
            [(id, ConversationMessageStatus::Completed
                    | ConversationMessageStatus::Cancelled
                    | ConversationMessageStatus::Failed)]
                if id == "past-checks"
        ),
        "{settled:?}"
    );
    fixture.still_usable().await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_waits_for_a_message_waiting_in_the_enqueue() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    let live = fixture.live().await;
    fixture.wait_until_idle(&live).await;
    let (release_mode, mode_gate) = oneshot::channel();
    *fixture.provider.mode_gate.lock().unwrap() = Some(mode_gate);
    let mut changing = tokio::spawn({
        let live = live.clone();
        async move {
            live.agent
                .acting_as(
                    ActionContext::new("person", "desktop", "mode-after-stop")
                        .unwrap()
                        .into(),
                )
                .settings()
                .set_approval_mode(ApprovalMode::Ask)
                .await
        }
    });
    tokio::time::timeout(BOUND, async {
        tokio::select! {
            _ = fixture.provider.mode_started.notified() => {}
            finished = &mut changing => {
                panic!("the mode change returned before the provider was asked: {finished:?}");
            }
        }
    })
    .await
    .expect("the mode change had not reached the provider");
    drop(live);
    let sending = fixture.send("in-enqueue", "In the enqueue", false);
    tokio::time::timeout(BOUND, async {
        while fixture
            .service
            .inner
            .records
            .mode_changes()
            .holders_and_waiters(&fixture.id)
            == 0
        {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the submission takes the lock");
    let stopping = fixture.stop();
    fixture.stop_meets_submission(&stopping).await;
    release_mode.send(()).unwrap();
    let _ = changing.await.unwrap();
    sending.await.unwrap().unwrap();
    stopping.await.unwrap().unwrap();
    let settled = fixture.settled().await;
    assert!(
        matches!(
            settled.as_slice(),
            [(id, ConversationMessageStatus::Completed
                    | ConversationMessageStatus::Cancelled
                    | ConversationMessageStatus::Failed)]
                if id == "in-enqueue"
        ),
        "{settled:?}"
    );
    fixture.still_usable().await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_after_the_enqueue_settles_the_message() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    let live = fixture.live().await;
    let (release, execution_gate) = oneshot::channel::<()>();
    *fixture.provider.execution_gate.lock().unwrap() = Some(execution_gate);
    fixture
        .send("admitted", "Admitted", false)
        .await
        .unwrap()
        .unwrap();
    fixture.provider.execution_started.notified().await;
    let stopping = fixture.stop();
    tokio::time::timeout(BOUND, async {
        while live.agent.state().phase() == Phase::Ready {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop reaches the agent while its turn runs");
    drop(live);
    release.send(()).unwrap();
    stopping.await.unwrap().unwrap();
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    let settled = fixture.settled().await;
    assert_eq!(
        settled,
        vec![("admitted".to_owned(), ConversationMessageStatus::Completed)]
    );
    fixture.still_usable().await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_that_cannot_take_the_lock_within_its_budget_carries_on() {
    let budget = Duration::from_millis(200);
    let fixture = Fixture::new(budget).await;
    fixture.live().await;
    let (release, gate) = oneshot::channel();
    *fixture.audit.release.lock().unwrap() = Some(gate);
    let sending = fixture.send("held", "Held past the budget", true);
    fixture.audit.entered.notified().await;
    let started = tokio::time::Instant::now();
    let stopped = tokio::time::timeout(BOUND, fixture.service.stop_active_agents())
        .await
        .expect("the stop answers within its budget");
    assert!(started.elapsed() >= budget);
    assert!(
        matches!(
            &stopped,
            Err(ConversationError::Retirement(failures))
                if failures.len() == 1
                    && failures[0].0 == fixture.id.to_string()
                    && failures[0].1.first() == &StopCause::OutOfTime
        ),
        "{stopped:?}"
    );
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 0);
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    release.send(()).unwrap();
    sending.await.unwrap().unwrap();
    tokio::time::timeout(BOUND, async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop carries on once the submission is done");
    assert!(matches!(
        fixture
            .service
            .read(fixture.id.clone(), caller("read"))
            .await,
        Err(ConversationError::Closed)
    ));
    let settled = fixture.settled_committed().await;
    assert!(
        matches!(
            settled.as_slice(),
            [(id, ConversationMessageStatus::Completed
                    | ConversationMessageStatus::Cancelled
                    | ConversationMessageStatus::Failed)]
                if id == "held"
        ),
        "{settled:?}"
    );
    assert!(
        matches!(
            fixture
                .send("during-close", "During the close", false)
                .await
                .unwrap(),
            Err(ConversationError::Closed)
        ),
        "a send before the slot is released is closed"
    );
    release_close.send(()).unwrap();
    fixture.wait_until_slot_released().await;
    fixture.still_usable().await;
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 2);
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_stops_the_owner_live_when_it_takes_the_lock() {
    desktop_stop_after_reopening(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_can_cancel_the_replacement_before_provider_attachment() {
    desktop_stop_after_reopening(true).await;
}

async fn desktop_stop_after_reopening(attachment_waits: bool) {
    let readiness = Arc::new(ReopeningReadiness::default());
    let fixture = Fixture::with_readiness(DELETION_BUDGETS.stop, Some(readiness.clone())).await;
    fixture.live().await;
    let (_release_attachment, attachment_gate) = oneshot::channel();
    if attachment_waits {
        *readiness.release.lock().unwrap() = Some(attachment_gate);
    }
    let (release_submission, submission_gate) = oneshot::channel();
    *fixture.audit.release.lock().unwrap() = Some(submission_gate);
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let closing = tokio::spawn({
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        async move { service.close(id, caller("person-close")).await }
    });
    tokio::time::timeout(BOUND, async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the person's close reaches the agent");
    let (_asked, submission) = fixture.service.submission_future(
        fixture.id.clone(),
        caller("reopens"),
        "reopens".into(),
        SubmittedMessage {
            person_words: Vec::new(),
            returns_ask: false,
            follow_up_of: None,
            expected_ask_id: None,
            expected_selection: None,
            sent_from: None,
            voice_grant_id: None,
            uploads: Vec::new(),
            text: "Reopens".into(),
            images: Vec::new(),
            files: vec![SubmittedFile {
                path: "/tmp/reopens.md".into(),
            }],
            artifact: None,
            press: None,
            screen: None,
        },
        SubmissionMode::Queue,
        Writer::Person(
            nessa_agent_domain::agent_execution::executions::Initiation::owner(),
            true,
        ),
        false,
        Carried::default(),
    );
    let mut submission = Box::pin(submission);
    for _ in 0..128 {
        if !tokio::task::coop::has_budget_remaining() {
            break;
        }
        tokio::task::consume_budget().await;
    }
    assert!(
        !tokio::task::coop::has_budget_remaining(),
        "the controlled poll starts with an exhausted cooperative budget"
    );
    let pending = poll_fn(|cx| {
        Poll::Ready(
            std::pin::pin!(tokio::task::unconstrained(submission.as_mut()))
                .poll(cx)
                .is_pending(),
        )
    })
    .await;
    assert!(pending, "the submission waits for the close's lock");
    assert_eq!(
        fixture
            .service
            .inner
            .records
            .mode_changes()
            .holders_and_waiters(&fixture.id),
        2,
        "the polled submission retains the held lock"
    );
    let sending = tokio::spawn(submission);
    let stopping = fixture.stop();
    tokio::time::timeout(BOUND, async {
        while fixture
            .service
            .inner
            .records
            .mode_changes()
            .holders_and_waiters(&fixture.id)
            < 3
        {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop retains the lock after the submission was queued");
    release_close.send(()).unwrap();
    closing.await.unwrap().unwrap();
    tokio::time::timeout(BOUND, fixture.audit.entered.notified())
        .await
        .expect("the replacement submission holds the lock in its audit");
    if attachment_waits {
        tokio::time::timeout(BOUND, readiness.entered.notified())
            .await
            .expect("the replacement attachment waits for runtime readiness");
    } else {
        tokio::time::timeout(BOUND, fixture.live())
            .await
            .expect("the replacement provider attaches while the submission holds the lock");
        assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 2);
    }
    release_submission.send(()).unwrap();
    let receipt = sending.await.unwrap().unwrap();
    assert_eq!(receipt.execution_id, "reopens");
    stopping.await.unwrap().unwrap();
    if attachment_waits {
        assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 1);
        assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    } else {
        assert_eq!(
            fixture.provider.open_calls.load(Ordering::SeqCst),
            2,
            "the message opened the conversation again"
        );
        assert_eq!(
            fixture.provider.close_calls.load(Ordering::SeqCst),
            2,
            "the stop stopped the agent the message opened"
        );
    }
    assert!(!fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .contains_key(&fixture.id));
    fixture.still_usable().await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn the_wait_for_the_lock_and_the_stop_share_one_budget() {
    let budget = Duration::from_millis(300);
    let fixture = Fixture::new(budget).await;
    fixture.live().await;
    let (release, gate) = oneshot::channel();
    *fixture.audit.release.lock().unwrap() = Some(gate);
    let (_release_close, close_gate) = oneshot::channel::<()>();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let sending = fixture.send("held", "Held for part of the budget", true);
    fixture.audit.entered.notified().await;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let _ = release.send(());
    });
    let started = tokio::time::Instant::now();
    let stopped = fixture.service.stop_active_agents().await;
    let spent = started.elapsed();
    assert!(
        matches!(
            &stopped,
            Err(ConversationError::Retirement(failures))
                if failures.len() == 1 && failures[0].1.first() == &StopCause::OutOfTime
        ),
        "{stopped:?}"
    );
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    assert!(
        spent < budget + Duration::from_millis(50),
        "the stop ended with its one budget, not a second one after the wait: {spent:?}"
    );
    sending.await.unwrap().unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_stop_that_runs_past_its_budget_carries_on_and_lets_the_agent_go() {
    let budget = Duration::from_millis(300);
    let fixture = Fixture::new(budget).await;
    fixture.live().await;
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let stopped = fixture.service.stop_active_agents().await;
    assert!(
        matches!(
            &stopped,
            Err(ConversationError::Retirement(failures))
                if failures.len() == 1 && failures[0].1.first() == &StopCause::OutOfTime
        ),
        "{stopped:?}"
    );
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    assert!(matches!(
        tokio::time::timeout(
            BOUND,
            fixture.service.read(fixture.id.clone(), caller("read")),
        )
        .await
        .expect("a read does not wait for the stop carrying on"),
        Err(ConversationError::Closed)
    ));
    assert!(matches!(
        fixture
            .send("after-budget", "After the budget", false)
            .await
            .unwrap(),
        Err(ConversationError::Closed)
    ));
    release_close.send(()).unwrap();
    fixture.wait_until_slot_released().await;
    fixture.still_usable().await;
    assert_eq!(
        fixture.provider.open_calls.load(Ordering::SeqCst),
        2,
        "the next send opened the conversation again"
    );
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_desktop_stop_whose_close_fails_leaves_its_owner_refusing_work() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    *fixture.provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    let stopped = fixture.service.stop_active_agents().await;
    assert!(
        matches!(
            &stopped,
            Err(ConversationError::Retirement(failures))
                if failures.len() == 1 && matches!(failures[0].1.first(), StopCause::Close(CloseError::Kept { .. }))
        ),
        "{stopped:?}"
    );
    assert!(fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .contains_key(&fixture.id));
    assert!(matches!(
        fixture
            .send("after-failure", "After the failure", true)
            .await
            .unwrap(),
        Err(ConversationError::Closed)
    ));
    assert_eq!(fixture.audit.recorded.load(Ordering::SeqCst), 0);
    *fixture.provider.close_failure.lock().unwrap() = None;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_of_a_message_the_stopping_owner_has_recovers_its_delivery() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    let (release_turn, execution_gate) = oneshot::channel::<()>();
    *fixture.provider.execution_gate.lock().unwrap() = Some(execution_gate);
    fixture.send("same", "Same", false).await.unwrap().unwrap();
    fixture.provider.execution_started.notified().await;
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let stopping = fixture.stop();
    let slot = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .get(&fixture.id)
        .cloned()
        .unwrap();
    tokio::time::timeout(BOUND, async {
        while !slot.stopping.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop marks the owner");
    drop(slot);
    let retried = fixture.send("same", "Same", false).await.unwrap();
    assert!(retried.is_ok(), "{retried:?}");
    let _ = release_turn.send(());
    let _ = release_close.send(());
    let _ = stopping.await.unwrap();
    let settled = fixture.settled().await;
    assert!(
        matches!(settled.as_slice(), [(id, _)] if id == "same"),
        "{settled:?}"
    );
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_during_a_desktop_stop_in_another_mode_is_refused_as_closed() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    let live = fixture.live().await;
    fixture.wait_until_idle(&live).await;
    fixture
        .service
        .set_approval_mode(
            fixture.id.clone(),
            caller("mode-auto"),
            ConversationApprovalMode::Auto,
        )
        .await
        .unwrap();
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let stopping = fixture.stop();
    tokio::time::timeout(BOUND, async {
        while live.agent.state().phase() == Phase::Ready {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the stop detaches the agent");
    drop(live);
    assert!(matches!(
        fixture
            .send("during-stop", "During the stop", false)
            .await
            .unwrap(),
        Err(ConversationError::Closed)
    ));
    release_close.send(()).unwrap();
    stopping.await.unwrap().unwrap();
    fixture.service.shutdown().await.unwrap();
}

fn slot_holding(value: OnceCell<Result<Arc<LiveConversation>, OpeningFailure>>) -> Arc<Slot> {
    Arc::new(Slot {
        acquisition: Arc::new(crate::application::service::OpeningResources::default()),
        value,
        ready: Notify::new(),
        started: AtomicBool::new(true),
        stopping: AtomicBool::new(false),
        touched: std::sync::atomic::AtomicU64::new(0),
        closing: std::sync::atomic::AtomicBool::new(false),
        closing_changes: tokio::sync::Mutex::new(()),
        asking_again: AtomicBool::new(false),
        offered: std::sync::Mutex::new(None),
    })
}

#[tokio::test]
async fn a_failed_opening_holding_its_slot_is_read_by_a_follower_as_its_history() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    fixture.stop().await.unwrap().unwrap();
    fixture.wait_until_slot_released().await;
    fixture.service.inner.conversations.lock().await.insert(
        fixture.id.clone(),
        slot_holding(OnceCell::new_with(Some(Err(OpeningFailure {
            pending_diagnostic: None,
            cause: ConversationError::Unavailable,
            holds: true,
        })))),
    );
    let (view, cursor) = fixture
        .service
        .read_at(fixture.id.clone(), caller("follow"), ReadOpening::LiveOnly)
        .await
        .expect("a follower reads the history");
    assert_eq!(view.lifecycle.phase, ConversationLifecyclePhase::Absent);
    assert!(!view.capabilities.queue);
    assert!(cursor.is_some());
    assert!(
        fixture
            .service
            .read_at(fixture.id.clone(), caller("read"), ReadOpening::Open)
            .await
            .is_err(),
        "a read reports the failed opening"
    );
}

#[tokio::test]
async fn spec_follow_033_an_opening_agent_is_not_waited_for() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    fixture.stop().await.unwrap().unwrap();
    fixture.wait_until_slot_released().await;
    let service = &fixture.service;
    let follow = || {
        let read = service.read_at(fixture.id.clone(), caller("follow"), ReadOpening::LiveOnly);
        tokio::time::timeout(BOUND, read)
    };
    let sending = service.inner.records.mode_changes().lock(&fixture.id).await;
    let waiting = async {
        tokio::task::yield_now().await;
        service
            .inner
            .conversations
            .lock()
            .await
            .insert(fixture.id.clone(), slot_holding(OnceCell::new()));
        service.inner.live_changes.publish(&fixture.id);
    };
    let (read, ()) = tokio::join!(follow(), waiting);
    let (view, _) = read.expect("not held by the send").unwrap();
    assert_eq!(view.lifecycle.phase, ConversationLifecyclePhase::Absent);
    drop(sending);
    let (view, _) = follow().await.expect("not held by the opening").unwrap();
    assert_eq!(view.lifecycle.phase, ConversationLifecyclePhase::Absent);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_access_request_for_access_the_chat_has_is_not_asked() {
    use crate::application::AccessRequestOutcome;
    use nessa_session_view::view::RaisedAccess;
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    let live = fixture.live().await;
    fixture.wait_until_idle(&live).await;
    fixture
        .service
        .set_approval_mode(
            fixture.id.clone(),
            caller("mode-auto"),
            ConversationApprovalMode::Auto,
        )
        .await
        .unwrap();
    let ask = |n: u8| format!("{n:032x}");
    assert_eq!(
        fixture
            .service
            .request_access(
                &fixture.id,
                &PrincipalId::new("person").unwrap(),
                RaisedAccess::Auto,
                ask(1),
                "Installs tools.".into()
            )
            .await
            .unwrap(),
        AccessRequestOutcome::Held
    );
    assert_eq!(
        fixture
            .service
            .request_access(
                &fixture.id,
                &PrincipalId::new("person").unwrap(),
                RaisedAccess::Full,
                ask(2),
                "Installs tools.".into()
            )
            .await
            .unwrap(),
        AccessRequestOutcome::Asked
    );
    drop(live);
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_onscreen_007_a_message_sent_again_inside_the_gateway_keeps_its_field() {
    let fixture = Fixture::new(DELETION_BUDGETS.stop).await;
    fixture.live().await;
    let caller_ = caller("live");
    let live = fixture.service.live_now(&fixture.id, &caller_).await;
    let live = live.unwrap().expect("the conversation is open");
    let (panel, mut told) = fixture.service.screen_asks().open(4);
    let (release_turn, turn_gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(turn_gate);
    let (release, gate) = oneshot::channel();
    *fixture.audit.release.lock().unwrap() = Some(gate);
    let sending = tokio::spawn({
        let (service, id) = (fixture.service.clone(), fixture.id.clone());
        async move {
            let message = SubmittedMessage {
                text: "make it six".into(),
                files: vec![SubmittedFile {
                    path: "/tmp/asked.md".into(),
                }],
                screen: Some(crate::application::SubmittedScreen {
                    app: "Mail".into(),
                    reach: crate::application::ScreenReach::All,
                    shown: None,
                    missed: Vec::new(),
                    connection: 4,
                }),
                ..SubmittedMessage::default()
            };
            let queued = SubmissionMode::Queue;
            service
                .submit(id, caller("ask"), "ask".into(), message, queued)
                .await
        }
    });
    tokio::time::timeout(BOUND, fixture.audit.entered.notified())
        .await
        .expect("the message reaches its audit");
    let closed = live
        .agent
        .close(nessa_agent_engine::handles::Close::Now)
        .await;
    closed.unwrap();
    drop(live);
    release.send(()).unwrap();
    let closing = fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await;
    closing.unwrap();
    tokio::time::timeout(BOUND, sending)
        .await
        .expect("the message is sent")
        .unwrap()
        .unwrap();
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 2);

    let turn = crate::application::ScreenTurn {
        conversation: fixture.id.clone(),
        execution: "ask".into(),
    };
    assert!(told.try_recv().is_err(), "the panel let go of the field");
    assert!(fixture.service.screen_asks().offered(&turn).is_some());
    release_turn.send(()).unwrap();
    let ended = tokio::time::timeout(BOUND, told.recv()).await.unwrap();
    let execution = "ask".to_owned();
    assert_eq!(
        ended,
        Some(nessa_workspace_windows::ScreenTold::Ended {
            execution,
            end: nessa_workspace_windows::ScreenEnd::Finished
        })
    );
    drop(panel);
}
