//! Listing reads ownership records, stored summaries, and live state, and opens
//! nothing; sending and completing a turn keep the summary current.
use super::{
    ConversationCaller, ConversationDependencies, ConversationError, ConversationLimits,
    ConversationService, ProviderSessionErasers, SubmissionMode, SubmittedFile, SubmittedMessage,
    MAX_LISTED_CONVERSATIONS,
};
use crate::domain::Creation;
use crate::{
    conversation_test_support::{
        only, AcceptingCreationAudit, AcceptingDeletionAudit, MemoryListing, MemoryRepository,
        MemorySummaries, ObservedPolicy, Provider, ProviderFactory, RecordingFileLinkAudit,
        RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
    },
    {
        application::{
            ConversationAccessPolicyEvaluator, ConversationFuture, ConversationListing,
            ConversationRepository, ConversationSummaries, ListedConversation, ListedConversations,
            ObservationCursor, ObservedConversations, Reader,
        },
        domain::{Conversation, ConversationDeletion},
        infrastructure::LocalConversationStore,
    },
};
use nessa_agent_domain::agent_execution::{
    prompts::{PromptText, UserMessage},
    sessions::SessionId,
};
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionUpdate, PlanProgress},
    sessions::{CommittedSession, SessionStorage, SessionStorageLease, StorageFuture},
};
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{params, Connection};
use nessa_session_store::InMemoryStorage;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationTitle,
};
use nessa_session_view::view::{ConversationListEntry, ConversationObservationCursor};
use nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES;
use nessa_types::agents::AgentId;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::oneshot;

/// `TestClock`'s one reading, which every summary written here carries.
const NOW: u64 = 1_700_000_000_123;

/// Session storage that counts every lease asked of it, however it is asked.
#[derive(Default)]
struct CountingStorage {
    inner: InMemoryStorage,
    opens: AtomicUsize,
}
impl SessionStorage for CountingStorage {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        self.inner.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        self.inner.open_existing(id)
    }
}

struct Listing {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    summaries: Arc<MemorySummaries>,
}
fn listing(limits: ConversationLimits) -> Listing {
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let summaries = Arc::new(MemorySummaries::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: Arc::new(CountingStorage::default()),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: repository.clone(),
                summaries: summaries.clone(),
            }),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        limits,
        None,
    )
    .unwrap();
    Listing {
        service,
        provider,
        repository,
        summaries,
    }
}
/// A service over the store that keeps conversations for real, so what a
/// list shows — ownership, order, the bound, and whether it is whole — is the
/// store's answer and not a substitute's.
struct Stored {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    storage: Arc<CountingStorage>,
    store: Arc<LocalConversationStore>,
    path: std::path::PathBuf,
    _directory: tempfile::TempDir,
}
fn stored(limits: ConversationLimits) -> Stored {
    stored_under(limits, crate::conversation_test_support::access_policy())
}
fn stored_under(
    limits: ConversationLimits,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> Stored {
    stored_with_agents(limits, policy, |provider| {
        only(Arc::new(Provider::new(provider)))
    })
}

fn stored_with_agents(
    limits: ConversationLimits,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    agents: impl FnOnce(Arc<ProviderFactory>) -> crate::application::ConversationAgents,
) -> Stored {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("metadata.sqlite3");
    let store = Arc::new(
        LocalConversationStore::open(&path)
            .unwrap()
            .with_access_policy(policy.clone()),
    );
    let provider = Arc::new(ProviderFactory::default());
    let storage = Arc::new(CountingStorage::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: agents(provider.clone()),
            storage: storage.clone(),
            metadata: store.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: store.clone(),
            listing: store.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        limits,
        None,
    )
    .unwrap();
    Stored {
        service,
        provider,
        storage,
        store,
        path,
        _directory: directory,
    }
}
/// `count` conversations of `principal`'s in `organization`, each said in at
/// `at(n)` and archived when `archived`, written in one transaction through a
/// connection of the test's own. Returned in the order written.
fn stored_many(
    stored: &Stored,
    organization: &str,
    principal: &str,
    count: u64,
    archived: bool,
    at: impl Fn(u64) -> u64,
) -> Vec<ConversationId> {
    stored_owned(
        stored,
        organization,
        ("person", principal),
        count,
        archived,
        at,
    )
}
/// [`stored_many`] for any owner `(kind, id)`. A group's are made by `person`.
fn stored_owned(
    stored: &Stored,
    organization: &str,
    (kind, principal): (&str, &str),
    count: u64,
    archived: bool,
    at: impl Fn(u64) -> u64,
) -> Vec<ConversationId> {
    let maker = if kind == "person" {
        principal
    } else {
        "person"
    };
    let mut raw = Connection::open(&stored.path).unwrap();
    let transaction = raw.transaction().unwrap();
    let written = (0..count)
        .map(|n| {
            let conversation = id();
            transaction.execute(
                "INSERT OR IGNORE INTO catalogue_owners (organization_id, owner_kind, owner_id, head) VALUES (?1, ?3, ?2, 0)",
                params![organization, principal, kind],
            ).unwrap();
            let revision: i64 = transaction.query_row(
                "UPDATE catalogue_owners SET head = head + 1 WHERE organization_id = ?1 AND owner_kind = ?3 AND owner_id = ?2 RETURNING head",
                params![organization, principal, kind], |row| row.get(0),
            ).unwrap();
            transaction
                .execute(
                    "INSERT INTO conversations (id, organization_id, owner_kind, owner_id, creator_surface, creator_id, creation_action,
                        creation_requested_at_ms, agent, model, approval_mode, creation_revision,
                        change_revision, app_namespace, creation_owner_kind, creation_owner_id)
                     VALUES (?1, ?2, ?6, ?3, 'panel', ?7, 'create', ?4, 'claude', 'test-model', 'ask', ?5, ?5, 'nessa', ?6, ?3)",
                    params![conversation.to_string(), organization, principal, at(n) as i64, revision, kind, maker],
                )
                .unwrap();
            transaction
                .execute(
                    "INSERT INTO summaries VALUES (?1, 'Said', 'said', ?2, ?3, NULL)",
                    params![conversation.to_string(), at(n) as i64, archived],
                )
                .unwrap();
            conversation
        })
        .collect();
    transaction.commit().unwrap();
    written
}
async fn stored_put(
    stored: &Stored,
    id: &ConversationId,
    organization: &str,
    principal: &str,
    at: u64,
) {
    let record = Conversation::new(
        id.clone(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new(organization).unwrap(),
                PrincipalId::new(principal).unwrap(),
            ),
            PrincipalId::new(principal).unwrap(),
            "panel".into(),
            "create".into(),
            at,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    ConversationRepository::create(stored.store.as_ref(), record)
        .await
        .unwrap();
}
async fn stored_say(stored: &Stored, id: &ConversationId, text: &str, at: u64) {
    ConversationSummaries::record(
        stored.store.as_ref(),
        id,
        ConversationSummary::after_message(None, text, None, at),
        "default",
        None,
    )
    .await
    .unwrap();
}
/// Change one stored row the way only a hand edit could.
fn damage(stored: &Stored, statement: &str, id: &ConversationId) {
    Connection::open(&stored.path)
        .unwrap()
        .execute(statement, [id.to_string()])
        .unwrap();
}
fn id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}
fn caller(organization: &str, principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new(organization).unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".into(),
        action_id: "list".into(),
        person: None,
    }
}
fn owner() -> ConversationCaller {
    caller("org", "person")
}
fn put(listing: &Listing, id: &ConversationId, organization: &str, principal: &str, at: u64) {
    let record = Conversation::new(
        id.clone(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new(organization).unwrap(),
                PrincipalId::new(principal).unwrap(),
            ),
            PrincipalId::new(principal).unwrap(),
            "panel".into(),
            "create".into(),
            at,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    listing
        .repository
        .records
        .lock()
        .unwrap()
        .insert(id.clone(), record);
}
fn summarize(listing: &Listing, id: &ConversationId, text: &str, at: u64) {
    listing.summaries.summaries.lock().unwrap().insert(
        id.clone(),
        ConversationSummary::after_message(None, text, None, at),
    );
}
fn ids(entries: &[ConversationListEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| entry.conversation_id.clone())
        .collect()
}
fn message(text: &str) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    }
}
/// The owner's list, once `ready` holds of it.
async fn listed_when(
    service: &ConversationService,
    ready: impl Fn(&[ConversationListEntry]) -> bool,
) -> Vec<ConversationListEntry> {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let listed = service.list(owner(), false).await.unwrap().conversations;
            if ready(&listed) {
                return listed;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the list reaches the expected state")
}

#[tokio::test]
async fn listing_shows_only_the_callers_conversations_and_opens_nothing() {
    // Room for one live conversation, so a list that opened or reserved one
    // would leave no room for the creation at the end.
    let listing = stored(ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    });
    let mine = id();
    let another_principal = id();
    let another_organization = id();
    let another_by_case = id();
    stored_put(&listing, &mine, "org", "person", 10).await;
    stored_say(&listing, &mine, "mine", 15).await;
    stored_put(&listing, &another_principal, "org", "other", 20).await;
    stored_say(&listing, &another_principal, "not yours", 40).await;
    stored_put(&listing, &another_organization, "elsewhere", "person", 30).await;
    stored_say(&listing, &another_organization, "not yours either", 50).await;
    // Ownership is the owner's text exactly: one letter's case is somebody
    // else.
    stored_put(&listing, &another_by_case, "org", "Person", 30).await;
    stored_say(&listing, &another_by_case, "nor this", 60).await;

    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.complete);
    assert_eq!(
        listed.conversations,
        [ConversationListEntry {
            conversation_id: mine.to_string(),
            title: Some("mine".into()),
            preview: Some("mine".into()),
            created_at_ms: 10,
            updated_at_ms: 15,
            running: false,
            archived: false,
            channel_id: None,
            ask: None,
            running_since_ms: None,
            plan: None,
            questions: Vec::new(),
        }]
    );
    for ((organization, principal), expected) in [
        (("org", "other"), &another_principal),
        (("elsewhere", "person"), &another_organization),
        (("org", "Person"), &another_by_case),
    ] {
        assert_eq!(
            ids(&listing
                .service
                .list(caller(organization, principal), false)
                .await
                .unwrap()
                .conversations),
            [expected.to_string()]
        );
    }
    assert!(listing
        .service
        .list(caller("nobody", "nobody"), false)
        .await
        .unwrap()
        .conversations
        .is_empty());
    // No provider opened, and no session storage asked for a lease.
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(listing.storage.opens.load(Ordering::SeqCst), 0);

    // Listing took no live slot: the one slot there is still opens a new one.
    let created = id();
    listing
        .service
        .create(
            created.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    stored_say(&listing, &created, "live", 60).await;
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 1);
    let opens = listing.storage.opens.load(Ordering::SeqCst);
    // And a live conversation is listed without being opened again, or its
    // storage asked for again.
    let listed = listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations;
    assert_eq!(listed.len(), 2);
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(listing.storage.opens.load(Ordering::SeqCst), opens);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_conversation_nothing_was_said_in_is_not_listed() {
    let listing = listing(ConversationLimits::default());
    // Opened only to hold an upload, say, and never written in.
    let quiet = id();
    put(&listing, &quiet, "org", "person", 10);
    for archived in [false, true] {
        assert!(listing
            .service
            .list(owner(), archived)
            .await
            .unwrap()
            .conversations
            .is_empty());
    }
    // Once something is said, it is.
    summarize(&listing, &quiet, "hello", 20);
    assert_eq!(
        ids(&listing
            .service
            .list(owner(), false)
            .await
            .unwrap()
            .conversations),
        [quiet.to_string()]
    );
}

#[tokio::test]
async fn archiving_a_conversation_nothing_was_said_in_changes_nothing() {
    let listing = listing(ConversationLimits::default());
    let quiet = id();
    put(&listing, &quiet, "org", "person", 30);
    // Not applied, and nothing is made: it stays out of both lists, before an
    // unarchive and after it.
    for archived in [true, false] {
        assert!(!listing
            .service
            .archive(quiet.clone(), owner(), archived)
            .await
            .unwrap());
        for listed in [false, true] {
            assert!(listing
                .service
                .list(owner(), listed)
                .await
                .unwrap()
                .conversations
                .is_empty());
        }
    }
    assert!(listing.summaries.summaries.lock().unwrap().is_empty());
    assert_eq!(listing.summaries.writes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_read_carries_the_title_the_list_shows() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    // Nothing said yet: no title, in either.
    let view = listing
        .service
        .read(conversation.clone(), owner())
        .await
        .unwrap();
    assert_eq!(view.title, None);
    listing
        .service
        .submit(
            conversation.clone(),
            owner(),
            "first".into(),
            message("**Plan** the 3-day trip\nand more"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations;
    let view = listing
        .service
        .read(conversation.clone(), owner())
        .await
        .unwrap();
    assert_eq!(view.title.as_deref(), Some("Plan the 3-day trip"));
    assert_eq!(view.title, listed[0].title);
    // One rule: change the stored title and both follow it.
    listing.summaries.summaries.lock().unwrap().insert(
        conversation.clone(),
        ConversationSummary::after_message(None, "Renamed", None, NOW),
    );
    let view = listing
        .service
        .read(conversation.clone(), owner())
        .await
        .unwrap();
    assert_eq!(view.title.as_deref(), Some("Renamed"));
    assert_eq!(
        listing
            .service
            .list(owner(), false)
            .await
            .unwrap()
            .conversations[0]
            .title,
        view.title
    );
    // A summary that cannot be read costs the view its title, not the read.
    listing.summaries.load_fails.store(true, Ordering::SeqCst);
    let view = listing
        .service
        .read(conversation.clone(), owner())
        .await
        .unwrap();
    assert_eq!(view.title, None);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn listing_refuses_a_caller_whose_action_cannot_be_recorded_and_after_retirement() {
    let listing = listing(ConversationLimits::default());
    let mut invalid = owner();
    invalid.action_id = "line\nbreak".into();
    assert!(matches!(
        listing.service.list(invalid, false).await,
        Err(ConversationError::InvalidInput)
    ));
    listing.service.shutdown().await.unwrap();
    assert!(matches!(
        listing.service.list(owner(), false).await,
        Err(ConversationError::Unavailable)
    ));
}

#[tokio::test]
async fn the_bound_is_applied_after_ownership_and_keeps_the_newest() {
    let listing = stored(ConversationLimits::default());
    let bound = MAX_LISTED_CONVERSATIONS as u64;
    // More than a whole list of somebody else's conversations, every one of
    // them newer than anything the caller has.
    stored_many(&listing, "org", "other", bound + 100, false, |n| 10_000 + n);
    let mine = stored_many(&listing, "org", "person", 3, false, |n| n);
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.complete);
    assert_eq!(
        ids(&listed.conversations),
        mine.iter()
            .rev()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );

    // Past the bound, the oldest of the caller's own are the ones left out.
    let mut own = mine;
    own.extend(stored_many(
        &listing,
        "org",
        "person",
        bound + 7,
        false,
        |n| 3 + n,
    ));
    let listed = listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations;
    assert_eq!(listed.len(), MAX_LISTED_CONVERSATIONS);
    assert_eq!(
        ids(&listed),
        own.iter()
            .rev()
            .take(MAX_LISTED_CONVERSATIONS)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    assert!(listed
        .windows(2)
        .all(|pair| pair[0].updated_at_ms > pair[1].updated_at_ms));
}

#[tokio::test]
async fn newest_summary_first_then_identity_and_an_unreadable_row_is_counted_not_shown() {
    let listing = stored(ConversationLimits::default());
    let [older, tied_low, tied_high] = {
        let mut three = [id(), id(), id()];
        three[1..].sort_by_key(ToString::to_string);
        three
    };
    stored_put(&listing, &older, "org", "person", 50).await;
    stored_say(&listing, &older, "older", 50).await;
    stored_put(&listing, &tied_high, "org", "person", 2).await;
    stored_put(&listing, &tied_low, "org", "person", 1).await;
    stored_say(&listing, &tied_high, "high", 100).await;
    stored_say(&listing, &tied_low, "low", 100).await;
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.complete);
    assert_eq!(
        ids(&listed.conversations),
        [
            tied_low.to_string(),
            tied_high.to_string(),
            older.to_string()
        ]
    );
    let first = &listed.conversations[0];
    assert_eq!(first.title.as_deref(), Some("low"));
    assert_eq!(first.preview.as_deref(), Some("low"));
    assert_eq!(first.created_at_ms, 1);
    assert_eq!(first.updated_at_ms, 100);

    // A summary, or a record, that cannot be read back is left out of the
    // list its stored flag files it under, and that list says it is not
    // whole. The other list never met it and is.
    for statement in [
        "UPDATE summaries SET title = '' WHERE conversation_id = ?1",
        "UPDATE conversations SET creator_surface = '' WHERE id = ?1",
    ] {
        let raw = Connection::open(&listing.path).unwrap();
        raw.execute(statement, [tied_low.to_string()]).unwrap();
        let listed = listing.service.list(owner(), false).await.unwrap();
        assert_eq!(
            ids(&listed.conversations),
            [tied_high.to_string(), older.to_string()],
            "{statement}"
        );
        assert!(!listed.complete, "{statement}");
        assert!(listing.service.list(owner(), true).await.unwrap().complete);
        // Repaired, it is back, and the list is whole again.
        raw.execute(
            "UPDATE summaries SET title = 'low' WHERE conversation_id = ?1",
            [tied_low.to_string()],
        )
        .unwrap();
        raw.execute(
            "UPDATE conversations SET creator_surface = 'panel' WHERE id = ?1",
            [tied_low.to_string()],
        )
        .unwrap();
        assert!(listing.service.list(owner(), false).await.unwrap().complete);
    }
}

/// Docs: sdk-turn-progress (`SinceIffRunning`, `PlanIsThisTurn`).
#[tokio::test]
async fn a_running_turn_lists_its_start_and_its_plan_and_a_new_turn_starts_without_one() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let plan = PlanProgress::new(1, 1, 4).unwrap();
    *listing.provider.execution_updates.lock().unwrap() = vec![ExecutionUpdate::Plan(plan)];
    let (release, gate) = oneshot::channel();
    *listing.provider.after_updates_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "first".into(),
            message("Plan the trip"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listed_when(&listing.service, |listed| {
        listed[0].running && listed[0].plan.is_some()
    })
    .await;
    assert!(listed[0].running_since_ms.is_some());
    let shown = listed[0].plan.unwrap();
    assert_eq!((shown.completed, shown.in_progress, shown.total), (1, 1, 4));

    release.send(()).unwrap();
    let listed = listed_when(&listing.service, |listed| !listed[0].running).await;
    assert_eq!(listed[0].running_since_ms, None);
    assert_eq!(listed[0].plan.map(|plan| plan.total), Some(4));

    let (release, gate) = oneshot::channel();
    *listing.provider.execution_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "second".into(),
            message("Now the hotel"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listed_when(&listing.service, |listed| listed[0].running).await;
    assert!(listed[0].running_since_ms.is_some());
    assert_eq!(
        listed[0].plan, None,
        "a new turn does not show the last turn's plan"
    );
    release.send(()).unwrap();
    listing.service.shutdown().await.unwrap();
}

/// Docs: sdk-turn-progress (a steering message dispatched on its own is a turn).
#[tokio::test]
async fn a_steering_message_run_on_its_own_lists_its_own_plan() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *listing.provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Plan(PlanProgress::new(1, 0, 3).unwrap())];
    let (release, gate) = oneshot::channel();
    *listing.provider.after_updates_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "steer".into(),
            message("Plan the trip"),
            SubmissionMode::Steer,
        )
        .await
        .unwrap();
    let listed = listed_when(&listing.service, |listed| {
        listed[0].running && listed[0].plan.is_some()
    })
    .await;
    assert!(listed[0].running_since_ms.is_some());
    assert_eq!(listed[0].plan.map(|plan| plan.total), Some(3));
    release.send(()).unwrap();
    listing.service.shutdown().await.unwrap();
}

/// Docs: sdk-turn-progress (an empty plan clears the plan).
#[tokio::test]
async fn an_empty_plan_clears_the_turns_plan_instead_of_listing_zero_steps() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *listing.provider.execution_updates.lock().unwrap() = vec![
        ExecutionUpdate::Plan(PlanProgress::new(1, 1, 4).unwrap()),
        ExecutionUpdate::Plan(PlanProgress::new(0, 0, 0).unwrap()),
    ];
    let (release, gate) = oneshot::channel();
    *listing.provider.after_updates_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "first".into(),
            message("Plan the trip"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listed_when(&listing.service, |listed| listed[0].running).await;
    assert_eq!(
        listed[0].plan, None,
        "an empty plan is no plan, not the one before it and not zero steps"
    );
    release.send(()).unwrap();
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn sending_titles_a_conversation_once_and_previews_what_was_said_last() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *listing.provider.execution_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "first".into(),
            message("  Plan the **trip**\nsecond line"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(3),
        listing.provider.execution_started.notified(),
    )
    .await
    .unwrap();
    // Accepted and running: the list shows the message, not yet a reply.
    let listed = listed_when(&listing.service, |listed| listed[0].running).await;
    assert_eq!(listed[0].title.as_deref(), Some("Plan the trip"));
    assert_eq!(
        listed[0].preview.as_deref(),
        Some("Plan the trip second line")
    );
    assert_eq!(listed[0].updated_at_ms, NOW);
    let writes = listing.summaries.writes.load(Ordering::SeqCst);
    assert_eq!(writes, 1);

    // A retry of the same submission says nothing new.
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "first".into(),
            message("  Plan the **trip**\nsecond line"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(listing.summaries.writes.load(Ordering::SeqCst), writes);

    // Completed: the reply is the last thing said.
    release.send(()).unwrap();
    let listed = listed_when(&listing.service, |listed| {
        listed[0].preview.as_deref() == Some("Response: Plan the trip second line")
    })
    .await;
    assert!(!listed[0].running);
    assert_eq!(listed[0].title.as_deref(), Some("Plan the trip"));

    // A later message never renames the conversation.
    listing
        .service
        .submit(
            conversation.clone(),
            caller("org", "person"),
            "second".into(),
            message("Something else"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listed_when(&listing.service, |listed| {
        listed[0].preview.as_deref() == Some("Response: Something else")
    })
    .await;
    assert_eq!(listed[0].title.as_deref(), Some("Plan the trip"));
    assert!(!listed[0].running);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_message_of_files_alone_is_titled_by_its_first_file() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel::<()>();
    *listing.provider.execution_gate.lock().unwrap() = Some(gate);
    listing
        .service
        .submit(
            conversation.clone(),
            owner(),
            "files".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: " ".into(),
                images: Vec::new(),
                files: vec![
                    SubmittedFile {
                        path: "/Users/ada/report.pdf".into(),
                    },
                    SubmittedFile {
                        path: "/Users/ada/other.pdf".into(),
                    },
                ],
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations;
    assert_eq!(listed[0].title.as_deref(), Some("report.pdf"));
    assert_eq!(listed[0].preview.as_deref(), Some("Attachment"));
    drop(release);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_summary_that_cannot_be_written_does_not_fail_the_message() {
    let listing = listing(ConversationLimits::default());
    listing.summaries.record_fails.store(true, Ordering::SeqCst);
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    listing
        .service
        .submit(
            conversation.clone(),
            owner(),
            "first".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .expect("the message is accepted although its summary was not written");
    // The turn still completes, and its reply's write is attempted and fails too.
    tokio::time::timeout(Duration::from_secs(3), async {
        while listing.summaries.writes.load(Ordering::SeqCst) < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let view = listing
        .service
        .read(conversation.clone(), owner())
        .await
        .unwrap();
    assert_eq!(view.messages.len(), 1);
    // Nothing of what was said could be kept, so the list has nothing to
    // show for it: stale, as a summary that cannot be written leaves it, and
    // the conversation itself is untouched.
    assert!(listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations
        .is_empty());

    // A summary that cannot be read is left alone, and the message still goes.
    listing
        .summaries
        .record_fails
        .store(false, Ordering::SeqCst);
    listing.summaries.load_fails.store(true, Ordering::SeqCst);
    let writes = listing.summaries.writes.load(Ordering::SeqCst);
    listing
        .service
        .submit(
            conversation.clone(),
            owner(),
            "second".into(),
            message("again"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(listing.summaries.writes.load(Ordering::SeqCst), writes);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_post_goes_over_only_a_message_whose_summary_was_written() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    let service = &listing.service;
    service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let said = async |text| {
        let message = UserMessage::text_only(PromptText::new(text).unwrap());
        service
            .summarize_message(&conversation, &message, None, None, None)
            .await
    };
    listing.summaries.record_fails.store(true, Ordering::SeqCst);
    assert_eq!(said("lost").await, None);
    listing
        .summaries
        .record_fails
        .store(false, Ordering::SeqCst);

    let first = said("first").await.unwrap();
    let second = said("second").await.unwrap();
    let writes = || listing.summaries.writes.load(Ordering::SeqCst);
    let before = writes();
    service
        .summarize_post_over(&conversation, first, "answers the first")
        .await;
    assert_eq!(writes(), before);
    service
        .summarize_post_over(&conversation, second, "answers the second")
        .await;
    assert_eq!(writes(), before + 1);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn archiving_moves_a_conversation_between_the_lists_and_a_new_message_brings_it_back() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let service = &listing.service;
    // Nothing said yet: it is in neither list, and archiving or unarchiving it
    // changes nothing and makes nothing to list.
    for archived in [true, false] {
        assert!(!service
            .archive(conversation.clone(), owner(), archived)
            .await
            .unwrap());
    }
    assert!(listing.summaries.summaries.lock().unwrap().is_empty());
    service
        .submit(
            conversation.clone(),
            owner(),
            "first".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    // Unarchiving what is not archived changes nothing, and says so.
    assert!(!service
        .archive(conversation.clone(), owner(), false)
        .await
        .unwrap());
    assert!(service
        .archive(conversation.clone(), owner(), true)
        .await
        .unwrap());
    // Repeated, including by the same request: already archived.
    assert!(!service
        .archive(conversation.clone(), owner(), true)
        .await
        .unwrap());
    assert!(service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations
        .is_empty());
    let archived = service.list(owner(), true).await.unwrap().conversations;
    assert_eq!(ids(&archived), [conversation.to_string()]);
    assert!(archived[0].archived);
    // Archiving stopped nothing and opened nothing.
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(listing.provider.close_calls.load(Ordering::SeqCst), 0);

    // A message in an archived conversation unarchives it.
    service
        .submit(
            conversation.clone(),
            owner(),
            "second".into(),
            message("again"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let listed = listed_when(service, |listed| {
        listed.first().is_some_and(|entry| !entry.archived)
    })
    .await;
    assert_eq!(ids(&listed), [conversation.to_string()]);
    assert!(!listed[0].archived);
    assert!(service
        .list(owner(), true)
        .await
        .unwrap()
        .conversations
        .is_empty());

    // Its reply, settling after a later archive, leaves it archived.
    assert!(service
        .archive(conversation.clone(), owner(), true)
        .await
        .unwrap());
    let summary = listing.summaries.summaries.lock().unwrap()[&conversation].clone();
    assert!(summary.archived());
    assert_eq!(summary.title().unwrap().as_str(), "hello");
    // Nobody else can archive it, and there is nothing to archive where
    // nothing was created.
    for (target, who) in [
        (conversation.clone(), caller("org", "other")),
        (id(), owner()),
    ] {
        assert!(matches!(
            service.archive(target, who, true).await,
            Err(ConversationError::NotFound)
        ));
    }
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_archive_that_cannot_be_written_fails_visibly() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    put(&listing, &conversation, "org", "person", 1);
    summarize(&listing, &conversation, "hello", 1);
    // Unlike the rest of a summary, this is somebody's decision: a failure to
    // keep it is the command's failure, not a line in a log.
    listing.summaries.record_fails.store(true, Ordering::SeqCst);
    assert!(matches!(
        listing
            .service
            .archive(conversation.clone(), owner(), true)
            .await,
        Err(ConversationError::Metadata)
    ));
    assert!(ids(&listing
        .service
        .list(owner(), false)
        .await
        .unwrap()
        .conversations)
    .contains(&conversation.to_string()));
    // Nor is an archive decided on a summary that could not be read.
    listing
        .summaries
        .record_fails
        .store(false, Ordering::SeqCst);
    listing.summaries.load_fails.store(true, Ordering::SeqCst);
    let writes = listing.summaries.writes.load(Ordering::SeqCst);
    assert!(matches!(
        listing
            .service
            .archive(conversation.clone(), owner(), true)
            .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(listing.summaries.writes.load(Ordering::SeqCst), writes);
}

fn title(value: &str) -> ConversationTitle {
    ConversationTitle::new(value).unwrap()
}

#[tokio::test]
async fn renaming_retitles_the_list_and_the_read_and_a_later_message_keeps_it() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    listing
        .service
        .create(
            conversation.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let service = &listing.service;
    // Nothing said yet: nothing listed, nothing to rename, nothing made.
    assert!(!service
        .rename(conversation.clone(), owner(), title("Lisbon"))
        .await
        .unwrap());
    assert!(listing.summaries.summaries.lock().unwrap().is_empty());
    service
        .submit(
            conversation.clone(),
            owner(),
            "first".into(),
            message("Plan the trip"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    // The title it already has changes nothing, and says so.
    assert!(!service
        .rename(conversation.clone(), owner(), title("Plan the trip"))
        .await
        .unwrap());
    let before = listing.summaries.summaries.lock().unwrap()[&conversation].clone();
    assert!(service
        .rename(conversation.clone(), owner(), title("Lisbon in May"))
        .await
        .unwrap());
    // Repeated, including by the same request: already that title.
    assert!(!service
        .rename(conversation.clone(), owner(), title("Lisbon in May"))
        .await
        .unwrap());
    let listed = service.list(owner(), false).await.unwrap().conversations;
    assert_eq!(listed[0].title.as_deref(), Some("Lisbon in May"));
    let view = service.read(conversation.clone(), owner()).await.unwrap();
    assert_eq!(view.title.as_deref(), Some("Lisbon in May"));
    // Nothing was said, so nothing else moved, the time included.
    let after = listing.summaries.summaries.lock().unwrap()[&conversation].clone();
    assert_eq!(after.preview(), before.preview());
    assert_eq!(after.updated_at_ms(), before.updated_at_ms());
    assert_eq!(after.archived(), before.archived());

    // A later message does not rename it back.
    service
        .submit(
            conversation.clone(),
            owner(),
            "second".into(),
            message("And Porto?"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    // Its summary was written before the send answered; a reply settling
    // since may have moved the preview, never the title.
    let listed = service.list(owner(), false).await.unwrap().conversations;
    assert_eq!(listed[0].title.as_deref(), Some("Lisbon in May"));
    let written = listing.summaries.summaries.lock().unwrap()[&conversation].clone();
    assert_eq!(written.title().unwrap().as_str(), "Lisbon in May");
    // Nobody else can rename it, and there is nothing to rename where
    // nothing was created.
    for (target, who) in [
        (conversation.clone(), caller("org", "other")),
        (id(), owner()),
    ] {
        assert!(matches!(
            service.rename(target, who, title("Mine now")).await,
            Err(ConversationError::NotFound)
        ));
    }
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_rename_that_cannot_be_written_fails_visibly() {
    let listing = listing(ConversationLimits::default());
    let conversation = id();
    put(&listing, &conversation, "org", "person", 1);
    summarize(&listing, &conversation, "hello", 1);
    // A title somebody chose is their decision, as an archive is.
    listing.summaries.record_fails.store(true, Ordering::SeqCst);
    assert!(matches!(
        listing
            .service
            .rename(conversation.clone(), owner(), title("Renamed"))
            .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(
        listing
            .service
            .list(owner(), false)
            .await
            .unwrap()
            .conversations[0]
            .title
            .as_deref(),
        Some("hello")
    );
    // Nor is a rename decided on a summary that could not be read.
    listing
        .summaries
        .record_fails
        .store(false, Ordering::SeqCst);
    listing.summaries.load_fails.store(true, Ordering::SeqCst);
    let writes = listing.summaries.writes.load(Ordering::SeqCst);
    assert!(matches!(
        listing
            .service
            .rename(conversation.clone(), owner(), title("Renamed"))
            .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(listing.summaries.writes.load(Ordering::SeqCst), writes);
}

#[tokio::test]
async fn a_list_says_whether_the_bound_left_any_out() {
    let listing = stored(ConversationLimits::default());
    let bound = MAX_LISTED_CONVERSATIONS as u64;
    // Another principal's conversations, and the caller's own that nothing
    // was said in, are not the caller's to list and never make it incomplete.
    stored_many(&listing, "org", "other", bound + 50, false, |n| n);
    for n in 0..10 {
        stored_put(&listing, &id(), "org", "person", n).await;
    }
    stored_many(&listing, "org", "person", bound - 1, false, |n| 1_000 + n);
    let under = listing.service.list(owner(), false).await.unwrap();
    assert_eq!(under.conversations.len(), MAX_LISTED_CONVERSATIONS - 1);
    assert!(under.complete);
    // Exactly at the bound, with nothing behind it: all of them.
    stored_many(&listing, "org", "person", 1, false, |_| 5_000);
    let at = listing.service.list(owner(), false).await.unwrap();
    assert_eq!(at.conversations.len(), MAX_LISTED_CONVERSATIONS);
    assert!(at.complete);
    // One more behind the bound: the list is cut, and says so.
    stored_many(&listing, "org", "person", 1, false, |_| 5_001);
    let past = listing.service.list(owner(), false).await.unwrap();
    assert_eq!(past.conversations.len(), MAX_LISTED_CONVERSATIONS);
    assert!(!past.complete);

    // The archived list is judged by its own filter: the default list's
    // conversations, one past its bound, do not count against it.
    stored_many(&listing, "org", "person", bound, true, |n| 10_000 + n);
    let archived = listing.service.list(owner(), true).await.unwrap();
    assert_eq!(archived.conversations.len(), MAX_LISTED_CONVERSATIONS);
    assert!(archived.complete);
    stored_many(&listing, "org", "person", 1, true, |_| 20_000);
    let archived = listing.service.list(owner(), true).await.unwrap();
    assert_eq!(archived.conversations.len(), MAX_LISTED_CONVERSATIONS);
    assert!(!archived.complete);
}

#[tokio::test]
async fn an_unreadable_row_makes_its_owners_list_incomplete_and_nobody_elses() {
    let listing = stored(ConversationLimits::default());
    let mine = id();
    stored_put(&listing, &mine, "org", "person", 1).await;
    stored_say(&listing, &mine, "mine", 2).await;
    let theirs = id();
    stored_put(&listing, &theirs, "org", "other", 1).await;
    stored_say(&listing, &theirs, "theirs", 2).await;
    assert!(listing.service.list(owner(), false).await.unwrap().complete);
    // Somebody else's record damaged: whose it is still reads, and it is not
    // the caller's, so the caller's list is whole. Its owner's is not.
    damage(
        &listing,
        "UPDATE conversations SET creation_action = '' WHERE id = ?1",
        &theirs,
    );
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert_eq!(ids(&listed.conversations), [mine.to_string()]);
    assert!(listed.complete);
    let other = listing
        .service
        .list(caller("org", "other"), false)
        .await
        .unwrap();
    assert!(other.conversations.is_empty());
    assert!(!other.complete);
    // The caller's own: left out, and the caller's list says so, in the list
    // its flag files it under.
    damage(
        &listing,
        "UPDATE conversations SET creation_action = '' WHERE id = ?1",
        &mine,
    );
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.conversations.is_empty());
    assert!(!listed.complete);
    assert!(listing.service.list(owner(), true).await.unwrap().complete);
    // And a stranger's list, which never met either, is whole.
    assert!(
        listing
            .service
            .list(caller("elsewhere", "someone"), false)
            .await
            .unwrap()
            .complete
    );
}

#[tokio::test]
async fn a_list_reads_only_the_callers_conversations_however_many_others_there_are() {
    let listing = stored(ConversationLimits::default());
    // Fifty thousand conversations of other people's, one of them damaged, and
    // three of the caller's.
    let others = stored_many(&listing, "org", "someone", 50_000, false, |n| n);
    damage(
        &listing,
        "UPDATE conversations SET creator_surface = '' WHERE id = ?1",
        &others[0],
    );
    let mine = stored_many(&listing, "org", "person", 3, false, |n| 100 + n);
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.complete);
    assert_eq!(
        ids(&listed.conversations),
        mine.iter()
            .rev()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    // What the list cost is the store's to show: its query reads only the
    // owner's rows (`the_list_query_reads_only_its_owners_rows_however_many_others_there_are`).
}

#[tokio::test]
async fn the_archive_filter_applies_before_the_bound() {
    let listing = stored(ConversationLimits::default());
    // A whole list of the caller's own archived conversations, every one of
    // them newer than the unarchived ones.
    let archived = stored_many(
        &listing,
        "org",
        "person",
        MAX_LISTED_CONVERSATIONS as u64 + 5,
        true,
        |n| 10_000 + n,
    );
    let unarchived = stored_many(&listing, "org", "person", 3, false, |n| n);
    // Archived ones take no place in the default list...
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(listed.complete);
    assert_eq!(
        ids(&listed.conversations),
        unarchived
            .iter()
            .rev()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    assert!(listed.conversations.iter().all(|entry| !entry.archived));
    // ...and asked for, they are bounded like any list, newest first.
    let listed = listing.service.list(owner(), true).await.unwrap();
    assert!(!listed.complete);
    assert_eq!(listed.conversations.len(), MAX_LISTED_CONVERSATIONS);
    assert_eq!(
        ids(&listed.conversations),
        archived
            .iter()
            .rev()
            .take(MAX_LISTED_CONVERSATIONS)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    assert!(listed.conversations.iter().all(|entry| entry.archived));
}

#[tokio::test]
async fn a_list_the_store_cannot_answer_fails_rather_than_showing_nothing() {
    let listing = stored(ConversationLimits::default());
    let mine = id();
    stored_put(&listing, &mine, "org", "person", 1).await;
    stored_say(&listing, &mine, "mine", 2).await;
    Connection::open(&listing.path)
        .unwrap()
        .execute_batch("PRAGMA foreign_keys = OFF; DROP TABLE summaries;")
        .unwrap();
    for archived in [false, true] {
        assert!(matches!(
            listing.service.list(owner(), archived).await,
            Err(ConversationError::Metadata)
        ));
    }
}

/// A listing that answers nothing and remembers how many rows it was asked for.
#[derive(Default)]
struct AskedLimit(std::sync::Mutex<Vec<usize>>);
impl ConversationListing for AskedLimit {
    fn changes(
        &self,
        _: &crate::application::Catalogue,
        _: bool,
        _: u64,
        _: Option<crate::application::ChangeCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, crate::application::ChangedConversations> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn listed(
        &self,
        _: &[nessa_conversation_core::ConversationId],
        _: bool,
        _: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn list(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        limit: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ListedConversations> {
        self.0.lock().unwrap().push(limit);
        Box::pin(async { Ok(ListedConversations::default()) })
    }
    fn observe(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        _: Option<ObservationCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations> {
        Box::pin(async {
            Ok(ObservedConversations {
                conversations: Vec::new(),
                complete: true,
                cursor: None,
            })
        })
    }
    fn owners_of_app(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn owners(&self) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[tokio::test]
async fn a_list_asks_for_one_row_past_its_bound_and_no_more() {
    let asked = Arc::new(AskedLimit::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: Arc::new(CountingStorage::default()),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: asked.clone(),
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
        None,
    )
    .unwrap();
    for archived in [false, true] {
        assert!(service.list(owner(), archived).await.unwrap().complete);
    }
    assert_eq!(
        *asked.0.lock().unwrap(),
        [MAX_LISTED_CONVERSATIONS + 1, MAX_LISTED_CONVERSATIONS + 1]
    );
}

/// A listing that answers with whatever it was given, whoever asks.
struct Answering(Vec<ListedConversation>);
impl ConversationListing for Answering {
    fn changes(
        &self,
        _: &crate::application::Catalogue,
        _: bool,
        _: u64,
        _: Option<crate::application::ChangeCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, crate::application::ChangedConversations> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn listed(
        &self,
        _: &[nessa_conversation_core::ConversationId],
        _: bool,
        _: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn list(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ListedConversations> {
        let conversations = self.0.clone();
        Box::pin(async move {
            Ok(ListedConversations {
                head: None,
                conversations,
                unreadable: 0,
            })
        })
    }
    fn observe(
        &self,
        _: &nessa_auth::domain::Owner,
        _: bool,
        cursor: Option<ObservationCursor>,
        _: usize,
        _: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations> {
        let conversations = if cursor.is_some() {
            Vec::new()
        } else {
            self.0.clone()
        };
        Box::pin(async move {
            Ok(ObservedConversations {
                conversations,
                complete: true,
                cursor: None,
            })
        })
    }
    fn owners_of_app(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn owners(&self) -> ConversationFuture<'_, Vec<nessa_auth::domain::Owner>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

/// A conversation of `principal` in `organization`, deleted by them when
/// `deleted`.
fn listed_record(organization: &str, principal: &str, deleted: bool) -> Conversation {
    let record = Conversation::new(
        id(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new(organization).unwrap(),
                PrincipalId::new(principal).unwrap(),
            ),
            PrincipalId::new(principal).unwrap(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    if !deleted {
        return record;
    }
    record
        .deleted(
            ConversationDeletion::new(
                OrganizationId::new(organization).unwrap(),
                PrincipalId::new(principal).unwrap(),
                "panel".into(),
                "delete".into(),
                2,
            )
            .unwrap(),
        )
        .unwrap()
}

/// A service whose listing answers `rows` whoever asks, admitted by `policy`.
fn answering(
    rows: &[Conversation],
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> ConversationService {
    let summary = ConversationSummary::after_message(None, "said", None, 3);
    let answered = rows
        .iter()
        .map(|conversation| ListedConversation {
            held: None,
            conversation: conversation.clone(),
            summary: summary.clone(),
        })
        .collect();
    ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: Arc::new(CountingStorage::default()),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Answering(answered)),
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
        None,
    )
    .unwrap()
}

#[tokio::test]
async fn a_list_shows_only_what_the_domain_lets_the_caller_see() {
    let mine = listed_record("org", "person", false);
    let rows = [
        mine.clone(),
        listed_record("org", "person", true),
        listed_record("org", "Person", false),
        listed_record("elsewhere", "person", false),
    ];
    let service = answering(&rows, crate::conversation_test_support::access_policy());
    let listed = service.list(owner(), false).await.unwrap();
    assert_eq!(ids(&listed.conversations), [mine.id().to_string()]);
}

/// A mixed list keeps the caller's live rows in order and drops the rest,
/// as asking row by row did, while the policy is asked once for each kind
/// of row (organization, owner, deletion), not once per row.
#[tokio::test]
async fn a_list_asks_the_policy_once_per_kind_of_row() {
    let mine = [
        listed_record("org", "person", false),
        listed_record("org", "person", false),
        listed_record("org", "person", false),
    ];
    let rows = [
        mine[0].clone(),
        listed_record("org", "person", true),
        listed_record("org", "Person", false),
        mine[1].clone(),
        listed_record("elsewhere", "person", false),
        listed_record("org", "person", true),
        listed_record("org", "Person", false),
        mine[2].clone(),
    ];
    let expected: Vec<String> = mine.iter().map(|row| row.id().to_string()).collect();
    let policy = Arc::new(ObservedPolicy::default());
    let service = answering(&rows, policy.clone());
    let listed = service.list(owner(), false).await.unwrap();
    assert_eq!(ids(&listed.conversations), expected);
    // Own live, own deleted, another owner, another organization.
    assert_eq!(policy.asked(), 4);
    let observed = service.observe(owner(), false, None).await.unwrap();
    assert_eq!(ids(&observed.conversations), expected);
    assert_eq!(policy.asked(), 8, "each call decides afresh");
}

/// A policy that cannot decide fails a list and an observation, as storage
/// trouble, rather than shortening either.
#[tokio::test]
async fn a_list_the_policy_cannot_decide_fails() {
    let rows = [
        listed_record("org", "person", false),
        listed_record("org", "person", true),
    ];
    let policy = Arc::new(ObservedPolicy::default());
    policy.undecide();
    let service = answering(&rows, policy);
    assert!(matches!(
        service.list(owner(), false).await,
        Err(ConversationError::Metadata)
    ));
    assert!(matches!(
        service.observe(owner(), false, None).await,
        Err(ConversationError::Metadata)
    ));
}

#[tokio::test]
async fn an_unreadable_row_inside_a_cut_window_costs_the_list_that_row() {
    let listing = stored(ConversationLimits::default());
    let bound = MAX_LISTED_CONVERSATIONS as u64;
    let mine = stored_many(&listing, "org", "person", bound + 5, false, |n| n);
    // Two of the newest, inside the window of one past the bound.
    for id in &mine[mine.len() - 2..] {
        damage(
            &listing,
            "UPDATE summaries SET title = '' WHERE conversation_id = ?1",
            id,
        );
    }
    let listed = listing.service.list(owner(), false).await.unwrap();
    // The 501 met, less the two that cannot be read: fewer than the bound,
    // though more stand behind it, and the list says it is not whole.
    assert_eq!(listed.conversations.len(), MAX_LISTED_CONVERSATIONS - 1);
    assert!(!listed.complete);
    assert_eq!(
        ids(&listed.conversations),
        mine[..mine.len() - 2]
            .iter()
            .rev()
            .take(MAX_LISTED_CONVERSATIONS - 1)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_page_asked_with_less_room_resumes_where_it_stopped() {
    let count = 23;
    let listing = stored(ConversationLimits::default());
    let mine = stored_many(&listing, "org", "person", count as u64, false, |n| n + 1);
    let person = PrincipalId::new("person").unwrap();
    for room in [1usize, 2, 5, 22, 23, 0] {
        let mut cursor = None;
        let mut seen = Vec::new();
        let mut pages = 0usize;
        loop {
            let page = listing
                .service
                .observe_for(
                    owner(),
                    false,
                    crate::application::ObservationPage {
                        cursor,
                        max_entries: room,
                    },
                    &Reader::Owner,
                    &person,
                    None,
                )
                .await
                .unwrap();
            pages += 1;
            assert!(page.conversations.len() <= room.max(1));
            seen.extend(page.conversations);
            if page.complete {
                break;
            }
            cursor = Some(page.cursor.expect("a shorter page names where to resume"));
            assert!(pages <= count, "room {room} did not finish");
        }
        assert_eq!(
            seen.iter()
                .map(|entry| entry.conversation_id.clone())
                .collect::<Vec<_>>(),
            mine.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "room {room}"
        );
    }
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn observing_every_stored_summary_opens_nothing() {
    let count = MAX_LISTED_CONVERSATIONS + MAX_CATALOGUE_ENTRIES + 1;
    let listing = stored(ConversationLimits::default());
    assert_eq!(ConversationLimits::default().max_conversations, 32);
    let mine = stored_many(&listing, "org", "person", count as u64, false, |n| n + 1);
    let _theirs = stored_many(&listing, "org", "other", 1, false, |_| 9);
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(!listed.complete);
    assert_eq!(listed.conversations.len(), MAX_LISTED_CONVERSATIONS);
    let mut cursor = None;
    let mut seen = Vec::new();
    let mut pages = 0usize;
    loop {
        let page = listing
            .service
            .observe(owner(), false, cursor)
            .await
            .unwrap();
        pages += 1;
        assert!(page.conversations.len() <= MAX_CATALOGUE_ENTRIES);
        assert!(page.conversations.iter().all(|entry| !entry.running));
        seen.extend(page.conversations);
        if page.complete {
            assert!(page.cursor.is_none());
            break;
        }
        cursor = Some(
            page.cursor
                .expect("an unfinished page names where to resume"),
        );
        assert!(pages < count, "the pass did not finish");
    }
    assert_eq!(pages, count.div_ceil(MAX_CATALOGUE_ENTRIES));
    assert_eq!(
        seen.iter()
            .map(|entry| entry.conversation_id.clone())
            .collect::<Vec<_>>(),
        mine.iter().map(ToString::to_string).collect::<Vec<_>>()
    );
    assert_eq!(
        seen.iter()
            .map(|entry| entry.conversation_id.clone())
            .collect::<HashSet<_>>()
            .len(),
        count
    );
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(listing.storage.opens.load(Ordering::SeqCst), 0);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_archived_page_advances_the_pass_without_listing_those_rows() {
    let listing = stored(ConversationLimits::default());
    let _archived = stored_many(
        &listing,
        "org",
        "person",
        MAX_CATALOGUE_ENTRIES as u64,
        true,
        |n| n + 1,
    );
    let kept = stored_many(&listing, "org", "person", 1, false, |_| 80);
    let first = listing.service.observe(owner(), false, None).await.unwrap();
    assert!(first.conversations.is_empty());
    assert!(!first.complete);
    let second = listing
        .service
        .observe(owner(), false, first.cursor)
        .await
        .unwrap();
    assert!(second.complete);
    assert!(second.cursor.is_none());
    assert_eq!(ids(&second.conversations), [kept[0].to_string()]);
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 0);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn observing_takes_no_live_slot_and_reading_still_does() {
    let listing = stored(ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    });
    let mine = id();
    stored_put(&listing, &mine, "org", "person", 10).await;
    stored_say(&listing, &mine, "mine", 15).await;
    let page = listing.service.observe(owner(), false, None).await.unwrap();
    assert!(page.complete);
    assert_eq!(ids(&page.conversations), [mine.to_string()]);
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(listing.storage.opens.load(Ordering::SeqCst), 0);
    // Observing took no live slot: the one slot still opens a new conversation,
    // and reading that conversation keeps it.
    let created = id();
    listing
        .service
        .create(
            created.clone(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 1);
    listing.service.read(created, owner()).await.unwrap();
    assert_eq!(listing.provider.open_calls.load(Ordering::SeqCst), 1);
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_unreadable_summary_leaves_the_page_unfinished_and_keeps_the_others() {
    let listing = stored(ConversationLimits::default());
    let mine = stored_many(&listing, "org", "person", 3, false, |n| n + 1);
    damage(
        &listing,
        "UPDATE summaries SET title = '' WHERE conversation_id = ?1",
        &mine[0],
    );
    let page = listing.service.observe(owner(), false, None).await.unwrap();
    assert!(!page.complete);
    assert!(page.cursor.is_none());
    assert_eq!(
        ids(&page.conversations),
        [mine[1].to_string(), mine[2].to_string()]
    );
    let listed = listing.service.list(owner(), false).await.unwrap();
    assert!(!listed.complete);
    assert_eq!(listed.conversations.len(), 2);
    // A descriptor the catalogue page cannot read fails that page. The call
    // still answers, unfinished, so the list already in hand can be kept.
    damage(
        &listing,
        "UPDATE conversations SET creator_surface = '' WHERE id = ?1",
        &mine[1],
    );
    let page = listing.service.observe(owner(), false, None).await.unwrap();
    assert!(!page.complete);
    assert!(page.cursor.is_none());
    assert!(page.conversations.is_empty());
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_observation_cursor_from_another_catalogue_is_refused() {
    let listing = stored(ConversationLimits::default());
    stored_many(&listing, "org", "person", 1, false, |_| 1);
    let refused = listing
        .service
        .observe(
            owner(),
            false,
            Some(ConversationObservationCursor {
                incarnation: "other-catalogue".into(),
                boundary: 1,
                creation: 1,
                id: id().to_string(),
                owner: None,
            }),
        )
        .await;
    assert!(matches!(
        refused,
        Err(ConversationError::CatalogueInvalidRequest)
    ));
    let empty = stored(ConversationLimits::default());
    let refused = empty
        .service
        .observe(
            owner(),
            false,
            Some(ConversationObservationCursor {
                incarnation: "other-catalogue".into(),
                boundary: 1,
                creation: 1,
                id: id().to_string(),
                owner: None,
            }),
        )
        .await;
    assert!(matches!(
        refused,
        Err(ConversationError::CatalogueInvalidRequest)
    ));
    listing.service.shutdown().await.unwrap();
    empty.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn the_catalogue_names_every_owner() {
    let stored = stored(ConversationLimits::default());
    stored_put(&stored, &id(), "org-a", "person-a", 1).await;
    stored_put(&stored, &id(), "org-b", "person-b", 2).await;
    let mut labeled: Vec<_> = stored
        .store
        .owners()
        .await
        .unwrap()
        .into_iter()
        .map(|owner| {
            (
                owner.organization().as_str().to_owned(),
                owner.subject().id().to_owned(),
            )
        })
        .collect();
    labeled.sort();
    assert_eq!(
        labeled,
        vec![
            ("org-a".into(), "person-a".into()),
            ("org-b".into(), "person-b".into())
        ]
    );
    stored.service.shutdown().await.unwrap();
}

/// `person` is in the groups `root` and `team`, and in no other.
struct InRootAndTeam;

impl nessa_auth::application::group_admin::GroupClosureReader for InRootAndTeam {
    fn closure(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<
        nessa_auth::application::group_admin::GroupClosure,
        nessa_auth::application::ports::AccessError,
    > {
        use nessa_auth::domain::GroupId;
        if principal.as_str() != "person" {
            return Err(nessa_auth::application::ports::AccessError::Denied);
        }
        Ok(nessa_auth::application::group_admin::GroupClosure {
            revision: 1,
            groups: vec![GroupId::new("team").unwrap(), GroupId::new("root").unwrap()],
            stands_for: None,
        })
    }
}

#[tokio::test]
async fn an_observation_walks_the_callers_catalogue_then_each_group_they_are_in() {
    use nessa_auth::domain::{GroupId, OwnerRef};
    let closure = Arc::new(InRootAndTeam);
    let policy: Arc<dyn ConversationAccessPolicyEvaluator> = Arc::new(
        crate::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(closure.clone()),
    );
    let listing = stored_under(ConversationLimits::default(), policy);
    listing.service.bind_group_closure(closure);
    let mine = stored_many(&listing, "org", "person", 2, false, |n| n + 1);
    let team = stored_owned(&listing, "org", ("group", "team"), 2, false, |n| n + 10);
    let root = stored_owned(&listing, "org", ("group", "root"), 1, false, |n| n + 20);
    stored_owned(&listing, "org", ("group", "other"), 1, false, |n| n + 30);
    let mut seen = Vec::new();
    let mut owners = Vec::new();
    let mut cursor = None;
    for _ in 0..10 {
        let page = listing
            .service
            .observe(owner(), false, cursor.take())
            .await
            .unwrap();
        seen.extend(
            page.conversations
                .into_iter()
                .map(|row| row.conversation_id),
        );
        if page.complete {
            assert!(page.cursor.is_none());
            break;
        }
        let next = page
            .cursor
            .expect("an unfinished walk names where it goes on");
        owners.push(next.owner.clone());
        cursor = Some(next);
    }
    let expected = mine
        .iter()
        .chain(&root)
        .chain(&team)
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(seen, expected);
    assert_eq!(
        owners,
        vec![
            Some(OwnerRef::Group(GroupId::new("root").unwrap())),
            Some(OwnerRef::Group(GroupId::new("team").unwrap())),
        ]
    );
    let forged = listing
        .service
        .observe(
            owner(),
            false,
            Some(ConversationObservationCursor {
                incarnation: "start".into(),
                boundary: 0,
                creation: 0,
                id: "00000000-0000-0000-0000-000000000000".into(),
                owner: Some(OwnerRef::Group(GroupId::new("other").unwrap())),
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        forged
            .conversations
            .into_iter()
            .map(|row| row.conversation_id)
            .collect::<Vec<_>>(),
        root.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "a cursor naming a group the caller is not in goes on with the next one they are in"
    );
    listing.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_pending_change_on_group_work_is_settled_for_a_member_and_not_for_a_stranger() {
    let closure = Arc::new(InRootAndTeam);
    let policy: Arc<dyn ConversationAccessPolicyEvaluator> = Arc::new(
        crate::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(closure.clone()),
    );
    let listing = stored_under(ConversationLimits::default(), policy);
    listing.service.bind_group_closure(closure);
    let team = stored_owned(&listing, "org", ("group", "team"), 1, false, |n| n + 1);
    let id = team[0].clone();
    let pending = |initiator: &str| {
        Connection::open(&listing.path).unwrap().execute(
            "INSERT INTO model_requests(agent,conversation_id,request_id,initiator,surface,prior_model,prior_mode,requested_model,state,requested_at_ms,prior_provider,prior_context,requested_provider,requested_context) VALUES('claude',?1,?2,?2,'panel','test-model','ask','second-model','pending',1,'gateway-test','test-model','gateway-test','second-model')",
            params![id.to_string(), initiator],
        ).unwrap();
    };
    pending("person");
    assert!(
        !matches!(
            listing.service.read(id.clone(), owner()).await,
            Err(ConversationError::ModelChangeUncertain)
        ),
        "a member's change outlives the move to the group"
    );
    Connection::open(&listing.path)
        .unwrap()
        .execute(
            "DELETE FROM model_requests WHERE conversation_id=?1",
            [id.to_string()],
        )
        .unwrap();
    pending("stranger");
    assert!(matches!(
        listing.service.read(id.clone(), owner()).await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    listing.service.shutdown().await.unwrap();
}

async fn changes_since(
    stored: &Stored,
    since: u64,
    limit: usize,
) -> (
    crate::application::CatalogueHead,
    Vec<crate::application::ListChange>,
) {
    let person = PrincipalId::new("person").unwrap();
    let catalogue =
        nessa_auth::domain::Owner::person(OrganizationId::new("org").unwrap(), person.clone());
    let scope = crate::application::ListScope {
        reader: &Reader::Owner,
        owner: &person,
        policy: None,
    };
    let mut after = None;
    let mut taken = Vec::new();
    loop {
        let page = stored
            .service
            .list_changes(
                owner(),
                false,
                &scope,
                &crate::application::Catalogue::whole(catalogue.clone()),
                crate::application::ChangePage {
                    since,
                    after,
                    limit,
                },
            )
            .await
            .unwrap();
        assert!(page.rows.len() <= limit);
        assert!(!page.unreadable);
        taken.extend(page.rows.into_iter().map(|(_, row)| row));
        match page.next {
            Some(next) => after = Some(next),
            None => return (page.head, taken),
        }
    }
}

#[tokio::test]
async fn the_change_query_pages_the_callers_rows_in_revision_order_and_then_only_what_moved() {
    let stored = stored(ConversationLimits::default());
    let mine = stored_many(&stored, "org", "person", 5, false, |n| 100 + n);
    stored_many(&stored, "org", "other", 3, false, |n| 200 + n);
    stored_many(&stored, "elsewhere", "person", 2, false, |n| 300 + n);

    let (head, every) = changes_since(&stored, 0, 2).await;
    let listed: Vec<String> = every
        .iter()
        .map(|row| match row {
            crate::application::ListChange::Listed(entry) => entry.conversation_id.clone(),
            crate::application::ListChange::Removed(id) => panic!("removed {id} on a first pass"),
        })
        .collect();
    assert_eq!(
        listed,
        mine.iter().map(ToString::to_string).collect::<Vec<_>>()
    );

    let (_, nothing) = changes_since(&stored, head.revision, 2).await;
    assert!(nothing.is_empty());

    assert!(stored
        .service
        .archive(mine[1].clone(), owner(), true)
        .await
        .unwrap());
    let (moved, archived) = changes_since(&stored, head.revision, 2).await;
    assert!(moved.revision > head.revision);
    assert_eq!(
        archived,
        [crate::application::ListChange::Removed(mine[1].to_string())]
    );
}

#[tokio::test]
async fn a_pass_reads_up_to_the_head_its_first_page_saw_and_the_next_pass_reads_the_rest() {
    let stored = stored(ConversationLimits::default());
    let mine = stored_many(&stored, "org", "person", 5, false, |n| 100 + n);
    let person = PrincipalId::new("person").unwrap();
    let catalogue =
        nessa_auth::domain::Owner::person(OrganizationId::new("org").unwrap(), person.clone());
    let catalogue = crate::application::Catalogue::whole(catalogue);
    let scope = crate::application::ListScope {
        reader: &Reader::Owner,
        owner: &person,
        policy: None,
    };
    let page = |after| {
        stored.service.list_changes(
            owner(),
            false,
            &scope,
            &catalogue,
            crate::application::ChangePage {
                since: 0,
                after,
                limit: 2,
            },
        )
    };
    let first = page(None).await.unwrap();
    let ids = |rows: &[(
        crate::application::ChangeCursor,
        crate::application::ListChange,
    )]| {
        rows.iter()
            .map(|(_, row)| match row {
                crate::application::ListChange::Listed(entry) => entry.conversation_id.clone(),
                crate::application::ListChange::Removed(id) => format!("removed {id}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&first.rows), [mine[0].to_string(), mine[1].to_string()]);

    assert!(stored
        .service
        .archive(mine[0].clone(), owner(), true)
        .await
        .unwrap());
    let group = nessa_auth::domain::Owner::new(
        OrganizationId::new("org").unwrap(),
        nessa_auth::domain::OwnerRef::Group(nessa_auth::domain::GroupId::new("team").unwrap()),
    );
    let moves = OwnerMoves::default();
    let moving = moves.moving().await;
    assert!(crate::application::ConversationRepository::transfer(
        stored.store.as_ref(),
        &mine[1],
        &crate::application::OwnerTransfer {
            from: catalogue.owner.clone(),
            to: group,
            initiator: person.clone(),
            surface: "test".to_owned(),
            action: "move".to_owned(),
            at_ms: 1,
        },
        &moving,
    )
    .await
    .unwrap());

    let mut rows = first.rows;
    let mut after = first.next;
    let head = loop {
        let next = page(after).await.unwrap();
        rows.extend(next.rows);
        match next.next {
            Some(next) => after = Some(next),
            None => break next.head,
        }
    };
    assert_eq!(head.revision, first.head.revision);
    assert_eq!(
        ids(&rows),
        mine.iter().map(ToString::to_string).collect::<Vec<_>>()
    );

    let (_, rest) = changes_since(&stored, head.revision, 2).await;
    let mut removed: Vec<_> = rest
        .iter()
        .map(|row| match row {
            crate::application::ListChange::Removed(id) => id.clone(),
            crate::application::ListChange::Listed(entry) => {
                panic!("listed {} again", entry.conversation_id)
            }
        })
        .collect();
    removed.sort();
    let mut expected = vec![mine[0].to_string(), mine[1].to_string()];
    expected.sort();
    assert_eq!(removed, expected);
}

#[tokio::test]
async fn an_unreadable_row_counts_toward_its_page_so_the_rows_after_it_are_still_paged() {
    let stored = stored(ConversationLimits::default());
    let mine = stored_many(&stored, "org", "person", 6, false, |n| 100 + n);
    Connection::open(&stored.path)
        .unwrap()
        .execute(
            "UPDATE conversations SET creation_action = printf('%.*c', 100000, 'x') WHERE id = ?1",
            [mine[0].to_string()],
        )
        .unwrap();
    let person = PrincipalId::new("person").unwrap();
    let catalogue =
        nessa_auth::domain::Owner::person(OrganizationId::new("org").unwrap(), person.clone());
    let scope = crate::application::ListScope {
        reader: &Reader::Owner,
        owner: &person,
        policy: None,
    };
    let mut after = None;
    let mut listed = Vec::new();
    let mut unreadable = false;
    loop {
        let page = stored
            .service
            .list_changes(
                owner(),
                false,
                &scope,
                &crate::application::Catalogue::whole(catalogue.clone()),
                crate::application::ChangePage {
                    since: 0,
                    after,
                    limit: 2,
                },
            )
            .await
            .unwrap();
        unreadable |= page.unreadable;
        listed.extend(page.rows.into_iter().map(|(_, row)| match row {
            crate::application::ListChange::Listed(entry) => entry.conversation_id,
            crate::application::ListChange::Removed(id) => panic!("removed {id}"),
        }));
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    assert!(unreadable);
    assert_eq!(
        listed,
        mine[1..]
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_pending_change_outlives_a_transfer_to_a_group_its_initiator_is_in() {
    use crate::application::OwnerTransfer;
    use nessa_auth::domain::{GroupId, Owner, OwnerRef};
    let closure = Arc::new(InRootAndTeam);
    let policy: Arc<dyn ConversationAccessPolicyEvaluator> = Arc::new(
        crate::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(closure.clone()),
    );
    let listing = stored_under(ConversationLimits::default(), policy);
    listing.service.bind_group_closure(closure);
    let mine = stored_many(&listing, "org", "person", 2, false, |n| n + 1);
    for id in &mine {
        Connection::open(&listing.path).unwrap().execute(
            "INSERT INTO model_requests(agent,conversation_id,request_id,initiator,surface,prior_model,prior_mode,requested_model,state,requested_at_ms,prior_provider,prior_context,requested_provider,requested_context) VALUES('claude',?1,'change','person','panel','test-model','ask','second-model','pending',1,'gateway-test','test-model','gateway-test','second-model')",
            params![id.to_string()],
        ).unwrap();
    }
    let organization = OrganizationId::new("org").unwrap();
    let person = Owner::person(organization.clone(), PrincipalId::new("person").unwrap());
    let moves = OwnerMoves::default();
    for (id, group) in mine.iter().zip(["team", "other"]) {
        let moving = moves.moving().await;
        let moved = listing
            .store
            .transfer(
                id,
                &OwnerTransfer {
                    from: person.clone(),
                    to: Owner::new(
                        organization.clone(),
                        OwnerRef::Group(GroupId::new(group).unwrap()),
                    ),
                    initiator: PrincipalId::new("person").unwrap(),
                    surface: "panel".into(),
                    action: "give".into(),
                    at_ms: 5,
                },
                &moving,
            )
            .await
            .unwrap();
        assert!(moved);
    }
    assert!(
        !matches!(
            listing.service.read(mine[0].clone(), owner()).await,
            Err(ConversationError::ModelChangeUncertain)
        ),
        "the initiator is in the group it moved to, so their change is settled"
    );
    assert!(
        listing
            .service
            .read(mine[1].clone(), owner())
            .await
            .is_err(),
        "moved to a group the initiator is not in, it is not theirs to settle or read"
    );
    listing.service.shutdown().await.unwrap();
}

#[path = "team_profiles.rs"]
mod team_profiles;
