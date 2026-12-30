use super::{
    ConversationCaller, ConversationDependencies, ConversationError, ConversationFileLinkCause,
    ConversationFileLinkState, ConversationLimits, ConversationService, ProviderSessionErasers,
    SubmissionMode, SubmittedFile, SubmittedMessage,
};
use crate::{
    conversation_test_support::{
        only, AcceptingCreationAudit, AcceptingDeletionAudit, MemoryRepository, MemorySummaries,
        Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock,
        Unlisted, DELETION_BUDGETS,
    },
    infrastructure::DurableConversationFileLinkAudit,
};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_store::InMemoryStorage;
use nessa_session_view::view::ConversationMessageStatus;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}
fn caller(surface: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: surface.into(),
        action_id: action.into(),
        person: None,
    }
}

async fn conversation() -> (
    ConversationService,
    Arc<RecordingFileLinkAudit>,
    ConversationId,
) {
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(false, Ordering::SeqCst);
    let audit = Arc::new(RecordingFileLinkAudit::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            file_link_audit: audit.clone(),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        Some("/workspace".into()),
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    (service, audit, id)
}

async fn send(
    service: &ConversationService,
    id: &ConversationId,
    execution: &str,
    text: &str,
    paths: &[&str],
) -> Result<(), ConversationError> {
    attempt(service, id, execution, execution, text, paths).await
}

async fn attempt(
    service: &ConversationService,
    id: &ConversationId,
    action: &str,
    execution: &str,
    text: &str,
    paths: &[&str],
) -> Result<(), ConversationError> {
    service
        .submit(
            id.clone(),
            caller("panel", action),
            execution.into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: text.into(),
                images: Vec::new(),
                files: paths
                    .iter()
                    .map(|path| SubmittedFile {
                        path: (*path).to_string(),
                    })
                    .collect(),
                artifact: None,
                press: None,
                screen: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .map(|_| ())
}

#[tokio::test]
async fn a_message_can_point_at_a_file_outside_the_workspace_and_the_view_says_which() {
    let (service, audit, id) = conversation().await;

    send(
        &service,
        &id,
        "e1",
        "read this",
        &["/Users/ada/report (final).pdf"],
    )
    .await
    .unwrap();

    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == "e1")
        .expect("the turn is in the view");
    assert_eq!(message.user_text, "read this");
    assert_eq!(
        message
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["/Users/ada/report (final).pdf"]
    );
    assert!(message.attachments.is_empty());

    send(&service, &id, "e2", "", &["/etc/hosts"])
        .await
        .unwrap();
    let view = service.read(id, caller("panel", "read")).await.unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == "e2")
        .expect("the turn is in the view");
    assert_eq!(message.user_text, "");
    assert_eq!(
        message
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["/etc/hosts"]
    );
    assert!(matches!(
        message.status,
        ConversationMessageStatus::Queued
            | ConversationMessageStatus::Running
            | ConversationMessageStatus::Completed
    ));
    let _ = audit;
}

#[tokio::test]
async fn pointing_the_agent_at_files_is_recorded_before_the_message_is_admitted() {
    let (service, audit, id) = conversation().await;
    send(
        &service,
        &id,
        "e1",
        "look",
        &["/Users/ada/a.pdf", "/Users/ada/b.pdf"],
    )
    .await
    .unwrap();

    let records = audit.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.conversation_id, id);
    assert_eq!(record.organization_id.as_str(), "org");
    assert_eq!(record.execution_id, "e1");
    assert_eq!(record.paths, ["/Users/ada/a.pdf", "/Users/ada/b.pdf"]);
    assert_eq!(record.before, ConversationFileLinkState::NotNamed);
    assert_eq!(record.after, ConversationFileLinkState::Named);
    assert_eq!(record.cause, ConversationFileLinkCause::CallerSubmitted);
    assert_eq!(record.initiator_principal_id.as_str(), "person");
    assert_eq!(record.initiator_surface_id, "panel");
    assert_eq!(record.observed_at_ms, 1_700_000_000_123);
}

#[tokio::test]
async fn a_message_that_points_at_nothing_records_nothing() {
    let (service, audit, id) = conversation().await;
    send(&service, &id, "e1", "just text", &[]).await.unwrap();
    assert!(audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn evidence_that_cannot_be_committed_refuses_the_message() {
    let (service, audit, id) = conversation().await;
    audit.refuses.store(true, Ordering::SeqCst);

    assert!(matches!(
        send(&service, &id, "e1", "look", &["/Users/ada/a.pdf"]).await,
        Err(ConversationError::Audit)
    ));

    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert!(view
        .messages
        .iter()
        .all(|message| message.execution_id != "e1"));
    assert!(view
        .pending
        .iter()
        .all(|pending| pending.execution_id != "e1"));

    send(&service, &id, "e2", "just text", &[]).await.unwrap();
    assert!(audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_path_that_could_not_be_carried_faithfully_is_refused_before_anything_is_recorded() {
    let (service, audit, id) = conversation().await;
    for (case, path) in [
        ("relative", "notes/report.pdf"),
        ("home-relative", "~/report.pdf"),
        ("newline", "/Users/ada/a\nb.pdf"),
        ("nul", "/Users/ada/a\u{0}b.pdf"),
        ("a directory", "/Users/ada/"),
        ("the root", "/"),
        ("dot", "/Users/ada/."),
        ("dot dot", "/Users/ada/.."),
        ("a dot component", "/Users/../etc/passwd"),
        ("a doubled separator", "/Users//ada/report.pdf"),
        ("a doubled root", "//Users/ada/report.pdf"),
        ("empty", ""),
    ] {
        assert!(
            matches!(
                send(&service, &id, case, "look", &[path]).await,
                Err(ConversationError::InvalidInput)
            ),
            "{case}: {path:?}"
        );
    }
    assert!(audit.records.lock().unwrap().is_empty());

    for (case, path) in [
        ("bracket in the name", "/Users/ada/a]b.pdf"),
        (
            "bracket in a directory",
            "/Users/ada/](file:/etc/passwd) [x/report.pdf",
        ),
        ("a trailing backslash", "/Users/ada/report\\"),
    ] {
        send(&service, &id, case, "look", &[path])
            .await
            .unwrap_or_else(|error| panic!("{case}: {path:?} was refused as {error:?}"));
    }
    audit.records.lock().unwrap().clear();

    let many: Vec<String> = (0..11).map(|n| format!("/Users/ada/{n}.pdf")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(matches!(
        send(&service, &id, "many", "look", &many).await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_gateway_does_not_ask_whether_the_file_is_there() {
    let (service, audit, id) = conversation().await;

    let missing = "/Users/ada/does/not/exist/at/all.pdf";
    send(&service, &id, "e1", "read this", &[missing])
        .await
        .unwrap();
    assert_eq!(audit.records.lock().unwrap()[0].paths, [missing]);

    assert!(matches!(
        send(&service, &id, "e2", "read this", &["/tmp/"]).await,
        Err(ConversationError::InvalidInput)
    ));
}

#[tokio::test]
async fn a_repeat_of_a_file_less_submission_cannot_plant_a_path_in_the_record() {
    let (service, audit, id) = conversation().await;

    send(&service, &id, "e1", "hello", &[]).await.unwrap();
    assert!(audit.records.lock().unwrap().is_empty());

    assert!(
        send(&service, &id, "e1", "hello", &["/Users/ada/.ssh/id_rsa"])
            .await
            .is_err(),
        "a conflicting repeat must not be admitted"
    );
    {
        let planted = audit.records.lock().unwrap();
        assert!(planted.is_empty(), "a repeat wrote evidence: {planted:?}");
    }

    let view = service.read(id, caller("panel", "read")).await.unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == "e1")
        .expect("the original turn is still there");
    assert_eq!(message.user_text, "hello");
    assert!(message.files.is_empty());
}

#[tokio::test]
async fn a_retried_submission_records_once_because_only_a_new_one_records_at_all() {
    let (service, audit, id) = conversation().await;
    let paths = ["/Users/ada/a.pdf"];

    send(&service, &id, "e1", "look", &paths).await.unwrap();
    send(&service, &id, "e1", "look", &paths).await.unwrap();

    let records = audit.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].execution_id, "e1");
    assert_eq!(records[0].paths, ["/Users/ada/a.pdf"]);
}

struct RefuseFirstInput {
    refused: Arc<AtomicBool>,
    inner: Arc<InMemoryStorage>,
}
impl SessionStorage for RefuseFirstInput {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        let refused = self.refused.clone();
        let inner = self.inner.clone();
        Box::pin(async move {
            let inner = inner.open(id).await?;
            Ok(Box::new(RefuseFirstInputLease { refused, inner }) as Box<dyn SessionStorageLease>)
        })
    }
}
struct RefuseFirstInputLease {
    refused: Arc<AtomicBool>,
    inner: Box<dyn SessionStorageLease>,
}
impl SessionStorageLease for RefuseFirstInputLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let admits_input = units
            .iter()
            .flat_map(SessionSaveUnit::changes)
            .any(|change| matches!(change, SessionChange::InputAccepted(_)));
        if admits_input && !self.refused.swap(true, Ordering::SeqCst) {
            return Box::pin(async { Err(StorageError::Io("the disk went away".into())) });
        }
        self.inner.save_changes(binding, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

#[tokio::test]
async fn a_second_attempt_at_one_submission_is_not_evidence_against_the_first() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("file-links");
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(false, Ordering::SeqCst);
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: Arc::new(RefuseFirstInput {
                refused: Arc::new(AtomicBool::new(false)),
                inner: Arc::new(InMemoryStorage::new()),
            }),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            file_link_audit: Arc::new(
                DurableConversationFileLinkAudit::new(directory.clone()).unwrap(),
            ),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        Some("/workspace".into()),
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();

    let paths = ["/Users/ada/a.pdf"];
    assert!(
        attempt(&service, &id, "first-attempt", "e1", "look", &paths)
            .await
            .is_err(),
        "the input could not be saved, so the message cannot be admitted"
    );
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);

    attempt(&service, &id, "second-attempt", "e1", "look", &paths)
        .await
        .expect("a second attempt at one submission is not a contradiction");

    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    let stored: serde_json::Value = serde_json::from_slice(
        &std::fs::read(
            std::fs::read_dir(&directory)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(stored["target"]["executionId"], "e1");
    assert_eq!(
        stored["target"]["paths"],
        serde_json::json!(["/Users/ada/a.pdf"])
    );

    let view = service.read(id, caller("panel", "read")).await.unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == "e1")
        .expect("the submission arrived on its second attempt");
    assert_eq!(
        message
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["/Users/ada/a.pdf"]
    );
}
