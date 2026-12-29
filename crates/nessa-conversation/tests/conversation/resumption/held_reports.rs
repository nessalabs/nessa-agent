use super::*;
use crate::application::session_key::conversation_session;
use crate::application::{ScheduleActor, ScheduledMessage};
use nessa_agent_ports::agent_execution::agents::{UsageLimit, UsageLimitKind, UsageLimitProvider};
use nessa_auth_ports::application::ports::Clock;
use nessa_session_store::RecordStorage;
use nessa_types::agents::AgentId;
use std::sync::atomic::AtomicU64;

pub(super) struct MovingClock(pub(super) AtomicU64);
impl Clock for MovingClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub(super) struct Desk {
    pub(super) durable: Durable,
    pub(super) service: ConversationService,
    storage: Arc<RecordStorage>,
    pub(super) schedule: Arc<dyn ScheduledMessageStore>,
    reports: Arc<dyn ThreadReportStore>,
    pub(super) clock: Arc<MovingClock>,
    _directory: TempDir,
}

pub(super) const RESET_AFTER_MS: u64 = 60_000;

impl Desk {
    pub(super) async fn new(with_schedule: bool) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let clock = Arc::new(MovingClock(AtomicU64::new(TestClock.unix_milliseconds())));
        let durable = Durable::new();
        let private = directory.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let schedule = scheduled_messages(&private);
        schedule
            .set_preference(true, ScheduleActor::system(), 1)
            .await
            .unwrap();
        let reports = thread_reports(&private);
        let service = durable.start_at_wired(
            storage.clone(),
            FailureBackoff::default(),
            clock.clone(),
            crate::application::ConversationWiring {
                commands: Some(storage.clone()),
                scheduled_messages: with_schedule.then(|| schedule.clone()),
                thread_reports: Some(reports.clone()),
                ..Default::default()
            },
        );
        Self {
            durable,
            service,
            storage,
            schedule,
            reports,
            clock,
            _directory: directory,
        }
    }

    pub(super) async fn restart_with_schedule(&mut self) {
        self.service.shutdown().await.unwrap();
        self.storage =
            Arc::new(RecordStorage::new(self._directory.path().join("records")).unwrap());
        self.service = self.durable.start_at_wired(
            self.storage.clone(),
            FailureBackoff::default(),
            self.clock.clone(),
            crate::application::ConversationWiring {
                commands: Some(self.storage.clone()),
                scheduled_messages: Some(self.schedule.clone()),
                thread_reports: Some(self.reports.clone()),
                ..Default::default()
            },
        );
    }

    fn limit(&self) -> AgentError {
        AgentError::UsageLimitReached(UsageLimit::timed_reset(
            UsageLimitProvider::of(AgentId::CLAUDE),
            UsageLimitKind::FiveHour,
            TestClock.unix_milliseconds() + RESET_AFTER_MS,
            None,
        ))
    }

    pub(super) async fn limited(&self) -> ConversationId {
        let id = failed_turn(
            &self.service,
            &self.durable,
            self.limit(),
            ProviderSessionState::Usable,
        )
        .await;
        tokio::time::timeout(BOUND, async {
            while self.outcomes(&id).await != [("Refactor the parser".to_owned(), true)] {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the turn ends in the limit");
        id
    }

    pub(super) async fn continuation(&self, id: &ConversationId) -> ScheduledMessage {
        tokio::time::timeout(BOUND, async {
            loop {
                if let Some(next) = self.schedule.open(&id.to_string()).await.unwrap() {
                    return next;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the continuation is scheduled")
    }

    async fn outcomes(&self, id: &ConversationId) -> Vec<(String, bool)> {
        self.storage
            .read_committed(conversation_session(id))
            .await
            .unwrap()
            .and_then(|committed| committed.snapshot().cloned())
            .map(|snapshot| {
                snapshot
                    .invocations
                    .iter()
                    .map(|turn| {
                        (
                            turn.request.user_message.text_str().to_owned(),
                            turn.result.is_some(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    async fn reports_to(&self, parent: &ConversationId, child: &ConversationId) {
        self.reports
            .save(&PendingReport {
                child: child.clone(),
                execution: "work".into(),
                report: ThreadReport {
                    parent: parent.clone(),
                    caller: caller("report"),
                    execution: "work-report".into(),
                },
            })
            .await
            .unwrap();
        arm_failure(&self.durable, &self.limit(), ProviderSessionState::Usable);
        self.service.resume_thread_reports().await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        *self.durable.provider.execution_reply.lock().unwrap() = None;
        *self
            .durable
            .provider
            .execution_observation_failure
            .lock()
            .unwrap() = None;
    }

    async fn turns_after_the_reset(&self, parent: &ConversationId) -> Vec<String> {
        self.clock.0.fetch_add(RESET_AFTER_MS, Ordering::SeqCst);
        self.service.deliver_due_scheduled().await;
        let mut texts = Vec::new();
        let _ = tokio::time::timeout(BOUND, async {
            while texts.len() < 3 {
                tokio::time::sleep(Duration::from_millis(20)).await;
                texts = self
                    .outcomes(parent)
                    .await
                    .into_iter()
                    .map(|(text, _)| text)
                    .collect();
            }
        })
        .await;
        texts
    }
}

fn assert_continued_then_told(texts: &[String]) {
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[1].ends_with("Refactor the parser"), "{texts:?}");
    assert!(texts[2].starts_with("[Thread report]"), "{texts:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_childs_report_waits_for_its_parents_scheduled_continuation() {
    let desk = Desk::new(true).await;
    let parent = desk.limited().await;
    let child = desk.limited().await;
    desk.continuation(&parent).await;
    desk.reports_to(&parent, &child).await;
    let texts = desk.turns_after_the_reset(&parent).await;
    desk.service.shutdown().await.unwrap();
    assert_continued_then_told(&texts);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_childs_report_waits_for_a_continuation_its_parent_has_yet_to_schedule() {
    let mut desk = Desk::new(false).await;
    let parent = desk.limited().await;
    let child = desk.limited().await;
    desk.restart_with_schedule().await;
    desk.reports_to(&parent, &child).await;
    let texts = desk.turns_after_the_reset(&parent).await;
    desk.service.shutdown().await.unwrap();
    assert_continued_then_told(&texts);
}
