//! A governed principal (an installed app): what it may keep and run is
//! decided where its create or send takes effect, a fence ends its work, and
//! stop and delete reach only what it owns.
use super::*;
use crate::application::{PrincipalAdmission, PrincipalUsage, SubmittedMessage};
use crate::conversation_test_support::{
    only, AcceptingCreationAudit, MemoryAttachments, MemoryRepository, MemorySummaries, Provider,
    ProviderFactory, RecordingDeletionAudit, RecordingFileLinkAudit, RecordingTurnOriginAudit,
    TestClock, Unlisted, DELETION_BUDGETS,
};
use nessa_auth::application::ports::PortFuture;
use nessa_sdk::infrastructure::session_storage::InMemoryStorage;
use std::sync::Mutex as StdMutex;
use tokio::sync::oneshot;

const APP: &str = "app:notes";

/// Admits an app at most `kept` conversations and `busy` at work, and
/// remembers what each call found. As the gateway's does, it can decide
/// only for a caller signed in with a credential.
struct Limits {
    kept: u64,
    busy: u64,
    asked: StdMutex<Vec<PrincipalUsage>>,
}

impl PrincipalAdmission for Limits {
    fn governs(&self, principal: &PrincipalId) -> bool {
        principal.as_str().starts_with("app:")
    }
    fn admit<'a>(
        &'a self,
        caller: &'a ConversationCaller,
        usage: PrincipalUsage,
    ) -> PortFuture<'a, bool, ()> {
        self.asked.lock().unwrap().push(usage);
        if caller.surface_id != "credential" {
            return Box::pin(async { Err(()) });
        }
        let admitted = (!usage.creates || usage.kept < self.kept)
            && (!usage.starts_work || usage.busy < self.busy);
        Box::pin(async move { Ok(admitted) })
    }
}

struct Fixture {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    limits: Arc<Limits>,
}

fn fixture(kept: u64, busy: u64) -> Fixture {
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let summaries = Arc::new(MemorySummaries::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(RecordingDeletionAudit::default()),
            attachments: Some(Arc::new(MemoryAttachments::default())),
            summaries: summaries.clone(),
            // The gate never asks the catalogue, which lists a conversation
            // only once its summary is written, or never: every count here
            // is read from the records.
            listing: Arc::new(Unlisted),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let limits = Arc::new(Limits {
        kept,
        busy,
        asked: StdMutex::default(),
    });
    service.bind_principal_admission(limits.clone());
    Fixture {
        service,
        provider,
        limits,
    }
}

fn as_principal(principal: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "credential".into(),
        action_id: action.into(),
        person: None,
    }
}

fn app(action: &str) -> ConversationCaller {
    as_principal(APP, action)
}

fn new_id() -> ConversationId {
    ConversationId::new(&Uuid::new_v4().to_string()).unwrap()
}

async fn create(
    fixture: &Fixture,
    id: &ConversationId,
    caller: ConversationCaller,
) -> Result<(), ConversationError> {
    fixture
        .service
        .create(
            id.clone(),
            caller,
            crate::application::RequestedConversation::default(),
        )
        .await
        .map(|_| ())
}

async fn send(
    fixture: &Fixture,
    id: &ConversationId,
    caller: ConversationCaller,
    turn: &str,
) -> Result<(), ConversationError> {
    fixture
        .service
        .submit(
            id.clone(),
            caller,
            turn.into(),
            SubmittedMessage {
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .map(|_| ())
}

/// Send a turn that keeps running until the returned sender is dropped.
async fn send_held(fixture: &Fixture, id: &ConversationId, turn: &str) -> oneshot::Sender<()> {
    let (release, gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    send(fixture, id, app(turn), turn).await.unwrap();
    tokio::time::timeout(
        Duration::from_secs(3),
        fixture.provider.execution_started.notified(),
    )
    .await
    .expect("the turn starts");
    release
}

async fn activity(fixture: &Fixture) -> PrincipalActivity {
    fixture
        .service
        .principal_activity(&app("activity"))
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_app_keeps_and_runs_only_what_it_is_admitted() {
    let fixture = fixture(2, 1);
    let (a, b, c) = (new_id(), new_id(), new_id());
    create(&fixture, &a, app("create-a")).await.unwrap();
    create(&fixture, &b, app("create-b")).await.unwrap();
    // A third is over what it may keep.
    assert!(matches!(
        create(&fixture, &c, app("create-c")).await,
        Err(ConversationError::PrincipalLimitReached)
    ));
    // A replay of a create that took effect is answered, not counted again.
    let asked = fixture.limits.asked.lock().unwrap().len();
    create(&fixture, &a, app("create-a")).await.unwrap();
    assert_eq!(fixture.limits.asked.lock().unwrap().len(), asked);
    // The owner is not governed: it keeps what it likes.
    create(&fixture, &new_id(), as_principal("person", "mine"))
        .await
        .unwrap();

    // One at work, counted from the moment it was admitted.
    let release = send_held(&fixture, &a, "turn-a1").await;
    assert_eq!(
        activity(&fixture).await,
        PrincipalActivity { kept: 2, busy: 1 }
    );
    // A second at work is refused: one more is over the limit.
    assert!(matches!(
        send(&fixture, &b, app("turn-b1"), "turn-b1").await,
        Err(ConversationError::PrincipalLimitReached)
    ));
    // A message to the one already at work spends nothing: the fence alone
    // decides it, so it passes without asking policy, even when the service
    // sends it itself, with no credential (an auto-pick's answer).
    let asked = fixture.limits.asked.lock().unwrap().len();
    send(&fixture, &a, app("turn-a2"), "turn-a2").await.unwrap();
    let service_sent = ConversationCaller {
        surface_id: nessa_protocol::conversation::view::AUTO_PICK_SURFACE.into(),
        ..app("turn-a3")
    };
    send(&fixture, &a, service_sent, "turn-a3").await.unwrap();
    assert_eq!(fixture.limits.asked.lock().unwrap().len(), asked);
    // Work it would start is still asked, and refused without a credential.
    let service_starts = ConversationCaller {
        surface_id: "gateway".into(),
        ..app("turn-b0")
    };
    assert!(matches!(
        send(&fixture, &b, service_starts, "turn-b0").await,
        Err(ConversationError::Unavailable)
    ));

    // Stop closes each at work, and answers once it has settled. The test
    // agent ends its turn only when let go, so it is let go while the stop
    // waits.
    let service = fixture.service.clone();
    let stopping = tokio::spawn(async move { service.stop_principal(&app("stop")).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop(release);
    assert_eq!(stopping.await.unwrap().unwrap(), 1);
    assert_eq!(
        activity(&fixture).await,
        PrincipalActivity { kept: 2, busy: 0 }
    );
    send(&fixture, &b, app("turn-b2"), "turn-b2").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fenced_app_starts_nothing_and_delete_leaves_it_nothing() {
    let fixture = fixture(10, 10);
    let a = new_id();
    create(&fixture, &a, app("create-a")).await.unwrap();
    let mine = new_id();
    create(&fixture, &mine, as_principal("person", "mine"))
        .await
        .unwrap();
    let other = new_id();
    create(&fixture, &other, as_principal("app:calendar", "theirs"))
        .await
        .unwrap();

    fixture.service.fence_principal(&app("fence")).await;
    assert!(matches!(
        create(&fixture, &new_id(), app("create-b")).await,
        Err(ConversationError::PrincipalFenced)
    ));
    assert!(matches!(
        send(&fixture, &a, app("turn-a1"), "turn-a1").await,
        Err(ConversationError::PrincipalFenced)
    ));
    // Another app, and the owner, are not fenced.
    send(
        &fixture,
        &other,
        as_principal("app:calendar", "turn-o1"),
        "turn-o1",
    )
    .await
    .unwrap();

    // Delete takes every one it keeps, and nothing of anyone else's.
    assert_eq!(
        fixture
            .service
            .delete_principal(&app("erase"))
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        activity(&fixture).await,
        PrincipalActivity { kept: 0, busy: 0 }
    );
    fixture
        .service
        .read(mine.clone(), as_principal("person", "read"))
        .await
        .unwrap();
    fixture
        .service
        .read(other.clone(), as_principal("app:calendar", "read"))
        .await
        .unwrap();

    // Issued a credential anew, it may work again.
    fixture.service.unfence_principal(&app("unfence")).await;
    create(&fixture, &new_id(), app("create-c")).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn creates_at_once_never_pass_on_the_same_count() {
    // The catalogue lists a conversation only once its summary is written,
    // after its create answered: the gate counts it from its record.
    let fixture = Arc::new(fixture(1, 10));
    let creates = (0..4).map(|n| {
        let fixture = fixture.clone();
        tokio::spawn(async move { create(&fixture, &new_id(), app(&format!("create-{n}"))).await })
    });
    let mut kept = 0;
    for create in creates {
        match create.await.unwrap() {
            Ok(()) => kept += 1,
            Err(ConversationError::PrincipalLimitReached) => {}
            Err(error) => panic!("{error:?}"),
        }
    }
    assert_eq!(kept, 1);
    assert_eq!(activity(&fixture).await.kept, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_014_work_run_while_unfenced_holds_off_a_fence() {
    let fixture = fixture(10, 10);
    let (entered, entered_seen) = oneshot::channel::<()>();
    let (finish, finished) = oneshot::channel::<()>();
    let service = fixture.service.clone();
    let running = tokio::spawn(async move {
        service
            .while_unfenced(&app("issue"), async move {
                entered.send(()).unwrap();
                finished.await.unwrap();
                "made"
            })
            .await
    });
    entered_seen.await.unwrap();
    let service = fixture.service.clone();
    let fence = tokio::spawn(async move { service.fence_principal(&app("fence")).await });
    tokio::task::yield_now().await;
    assert!(!fence.is_finished());
    finish.send(()).unwrap();
    assert!(matches!(running.await.unwrap(), Ok("made")));
    fence.await.unwrap();
    assert!(matches!(
        fixture
            .service
            .while_unfenced(&app("issue-2"), async { "made" })
            .await,
        Err(ConversationError::PrincipalFenced)
    ));
}
