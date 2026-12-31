use super::*;
use crate::application::{
    AgentPlace, AskForBase, AskForPlace, AskForWork, AskToSetBack, AskedTurn, BaseRefused,
    ChatSetups, ConversationAgentFuture, ConversationAgentSource, ConversationAgents,
    ConversationFolder, ConversationPlaces, DatabaseOutcome, Environments, OtherMachines,
    PlaceRefused, PlacedThread, PlacementError, StillOpen, WorkCarried, WorkChange, WorkInCopy,
    WorkOutcome, WorkStanding, WorkStart, WorkingCopies,
};
use crate::domain::{ChatDatabases, ChatSetup};
use crate::infrastructure::{in_process_environment, FilePlaces};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedCompleteness, CommittedFreshness, CommittedSession, CommittedStatus, SessionStorage,
    SessionStorageLease, StorageFuture,
};
use nessa_changes::{application::ComparedWith, domain::ObjectId};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use std::sync::atomic::AtomicUsize;

struct PausedPlacement {
    inner: FilePlaces,
    pause: AtomicBool,
    entered: Notify,
    release: Notify,
}
impl ConversationPlaces for PausedPlacement {
    fn read<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            if self.pause.swap(false, Ordering::SeqCst) {
                self.entered.notify_one();
                self.release.notified().await;
            }
            self.inner.read(conversation).await
        })
    }
    fn erase<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        self.inner.erase(conversation)
    }
}

struct CountedLeases {
    inner: Arc<dyn Environment>,
    opened: AtomicUsize,
}
impl Environment for CountedLeases {
    fn declaration(&self) -> EnvironmentDeclaration {
        self.inner.declaration()
    }
    fn open<'a>(
        &'a self,
        lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        provider: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.inner.open(lease, grant, provider)
    }
    fn account<'a>(&'a self, lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        self.inner.account(lease)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_owned_opening_sealed_during_placement_does_not_acquire_a_lease() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let placements = Arc::new(PausedPlacement {
        inner: FilePlaces::new(&root),
        pause: AtomicBool::new(false),
        entered: Notify::new(),
        release: Notify::new(),
    });
    let environment = Arc::new(CountedLeases {
        inner: in_process_environment(),
        opened: AtomicUsize::new(0),
    });
    let (service, storage, metadata, coordinator) = bound_fixture_with_capacity(
        &root,
        provider.clone(),
        Environments::new(environment.clone(), placements.clone()),
        true,
        1,
    )
    .await;
    let parent = id();
    opened(&service, &provider, &parent).await;
    let work = hold_turn(&service, &provider, &parent, "parent").await;
    let target = id();
    let before = environment.opened.load(Ordering::SeqCst);
    placements.pause.store(true, Ordering::SeqCst);
    let creating = tokio::spawn({
        let service = service.clone();
        let parent = parent.clone();
        let target = target.clone();
        async move {
            service
                .create_owned_thread(
                    source(&parent, "parent", "create-during-placement"),
                    target,
                    RequestedConversation::default(),
                )
                .await
        }
    });
    tokio::time::timeout(TURN_HOLD_HANG, placements.entered.notified())
        .await
        .unwrap();
    let lifetime = coordinator
        .child_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    let closing = tokio::spawn({
        let coordinator = coordinator.clone();
        let lifetime = lifetime.clone();
        async move {
            coordinator
                .end_lifetime(CloseCommand {
                    lifetime,
                    cause: LifetimeCause::HostClose,
                    initiator: Initiator::Host(
                        HostActor::new("person", "panel", "close-during-placement").unwrap(),
                    ),
                    external_attachment: false,
                    timeout: None,
                })
                .await
        }
    });
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while coordinator.lifetime_state(&lifetime) == Some(LifetimeState::Open) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    placements.release.notify_one();
    let created = tokio::time::timeout(TURN_HOLD_HANG, creating)
        .await
        .unwrap()
        .unwrap();
    let closed = tokio::time::timeout(TURN_HOLD_HANG, closing)
        .await
        .unwrap()
        .unwrap();
    assert!(created.is_err());
    assert_eq!(
        environment.opened.load(Ordering::SeqCst),
        before,
        "a lifetime sealed during placement acquired another lease"
    );
    assert!(
        matches!(
            closed,
            Ok(())
                | Err(nessa_agent_ports::agent_execution::subagents::OwnershipFailure::Incomplete)
        ),
        "{closed:?}"
    );
    coordinator
        .end_lifetime(CloseCommand {
            lifetime: lifetime.clone(),
            cause: LifetimeCause::Deletion,
            initiator: Initiator::Host(HostActor::new("other", "other", "later-close").unwrap()),
            external_attachment: false,
            timeout: None,
        })
        .await
        .unwrap();
    let original =
        Initiator::Host(HostActor::new("person", "panel", "close-during-placement").unwrap());
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    assert_eq!(
        coordinator.close_cause(&lifetime),
        Some(LifetimeCause::HostClose)
    );
    assert_eq!(
        coordinator.close_initiator(&lifetime),
        Some(original.clone())
    );
    let snapshot = SqliteOwnershipStore::open(&root.join("ownership.sqlite3"))
        .unwrap()
        .read()
        .await
        .unwrap();
    let row = snapshot
        .lifetimes
        .iter()
        .find(|row| row.lifetime_id == lifetime)
        .unwrap();
    assert_eq!(row.state, LifetimeState::Closed);
    assert_eq!(row.cause, Some(LifetimeCause::HostClose));
    assert_eq!(row.initiator, Some(original));
    child(&service, &parent, "parent", "after-placement-failure").await;
    assert_eq!(
        environment.opened.load(Ordering::SeqCst),
        before + 1,
        "the single reserved child capacity was released"
    );
    drop(work);
    retire(service, storage, metadata).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_root_sealed_during_first_placement_closes_from_its_actual_opening() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let placements = Arc::new(PausedPlacement {
        inner: FilePlaces::new(&root),
        pause: AtomicBool::new(false),
        entered: Notify::new(),
        release: Notify::new(),
    });
    let environment = Arc::new(CountedLeases {
        inner: in_process_environment(),
        opened: AtomicUsize::new(0),
    });
    let (service, storage, metadata, coordinator) = bound_fixture_with_capacity(
        &root,
        provider.clone(),
        Environments::new(environment.clone(), placements.clone()),
        true,
        1,
    )
    .await;
    let target = id();
    let before = environment.opened.load(Ordering::SeqCst);
    placements.pause.store(true, Ordering::SeqCst);
    let creating = tokio::spawn({
        let service = service.clone();
        let target = target.clone();
        async move {
            service
                .create(
                    target,
                    caller("create-during-placement"),
                    RequestedConversation::default(),
                )
                .await
        }
    });
    tokio::time::timeout(TURN_HOLD_HANG, placements.entered.notified())
        .await
        .unwrap();
    let opening = Arc::downgrade(
        service
            .inner
            .conversations
            .lock()
            .await
            .get(&target)
            .unwrap(),
    );
    let lifetime = coordinator
        .active_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    let closing = tokio::spawn({
        let coordinator = coordinator.clone();
        let lifetime = lifetime.clone();
        async move {
            coordinator
                .end_lifetime(CloseCommand {
                    lifetime,
                    cause: LifetimeCause::HostClose,
                    initiator: Initiator::Host(
                        HostActor::new("person", "panel", "close-during-placement").unwrap(),
                    ),
                    external_attachment: false,
                    timeout: None,
                })
                .await
        }
    });
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while coordinator.lifetime_state(&lifetime) == Some(LifetimeState::Open) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let closed = tokio::time::timeout(TURN_HOLD_HANG, closing)
        .await
        .unwrap()
        .unwrap();
    assert!(
        matches!(
            closed,
            Err(nessa_agent_ports::agent_execution::subagents::OwnershipFailure::Incomplete)
        ),
        "pending root: {closed:?}"
    );
    placements.release.notify_one();
    let created = tokio::time::timeout(TURN_HOLD_HANG, creating)
        .await
        .unwrap()
        .unwrap();
    assert!(created.is_err());
    assert_eq!(
        environment.opened.load(Ordering::SeqCst),
        before,
        "a lifetime sealed during placement acquired another lease"
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    tokio::time::timeout(TURN_HOLD_HANG, async {
        while opening.upgrade().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    coordinator
        .end_lifetime(CloseCommand {
            lifetime: lifetime.clone(),
            cause: LifetimeCause::Deletion,
            initiator: Initiator::Host(HostActor::new("other", "other", "later-close").unwrap()),
            external_attachment: false,
            timeout: None,
        })
        .await
        .unwrap();
    let original =
        Initiator::Host(HostActor::new("person", "panel", "close-during-placement").unwrap());
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    assert_eq!(
        coordinator.close_cause(&lifetime),
        Some(LifetimeCause::HostClose)
    );
    assert_eq!(
        coordinator.close_initiator(&lifetime),
        Some(original.clone())
    );
    let snapshot = SqliteOwnershipStore::open(&root.join("ownership.sqlite3"))
        .unwrap()
        .read()
        .await
        .unwrap();
    let row = snapshot
        .lifetimes
        .iter()
        .find(|row| row.lifetime_id == lifetime)
        .unwrap();
    assert_eq!(row.state, LifetimeState::Closed);
    assert_eq!(row.cause, Some(LifetimeCause::HostClose));
    assert_eq!(row.initiator, Some(original));
    retire(service, storage, metadata).await;
    drop(coordinator);
    let (service, storage, metadata, coordinator) = bound_fixture_with_capacity(
        &root,
        provider.clone(),
        Environments::new(environment.clone(), placements.clone()),
        true,
        1,
    )
    .await;
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    opened(&service, &provider, &target).await;
    let replacement = coordinator
        .active_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    assert_ne!(replacement, lifetime);
    assert_eq!(
        coordinator.lifetime_state(&replacement),
        Some(LifetimeState::Open)
    );
    assert_eq!(
        environment.opened.load(Ordering::SeqCst),
        before + 1,
        "the root can open normally after confirmed absence"
    );
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_root_without_completed_nonacquisition_cannot_claim_absence() {
    for fact in [None, Some(None), Some(Some(true))] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        let (service, storage, metadata, coordinator) =
            bound_fixture(&root, provider.clone(), true).await;
        let target = id();
        let acquisition = fact.map(|value| {
            let receipt = Arc::new(crate::application::service::OpeningResources::default());
            if let Some(value) = value {
                receipt.completion.set(value).unwrap();
            }
            receipt
        });
        service
            .ownership_gate(&target, &caller("bind").actor().unwrap(), acquisition)
            .await
            .unwrap();
        let lifetime = coordinator
            .active_lifetime_for_session(&conversation_session(&target))
            .unwrap();
        let result = coordinator
            .end_lifetime(CloseCommand {
                lifetime: lifetime.clone(),
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Host(
                    HostActor::new("person", "panel", "unconfirmed").unwrap(),
                ),
                external_attachment: false,
                timeout: None,
            })
            .await;
        assert!(
            matches!(
                result,
                Err(nessa_agent_ports::agent_execution::subagents::OwnershipFailure::Incomplete)
            ),
            "{fact:?}: {result:?}"
        );
        assert_eq!(
            coordinator.lifetime_state(&lifetime),
            Some(LifetimeState::Closing)
        );
        assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
        retire(service, storage, metadata).await;
    }
}

#[tokio::test]
async fn an_earlier_root_absence_cannot_release_a_later_held_lease() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata, coordinator) =
        bound_fixture(&root, provider.clone(), true).await;
    let target = id();
    let acquisition = Arc::new(crate::application::service::OpeningResources::default());
    acquisition.completion.set(false).unwrap();
    service
        .ownership_gate(
            &target,
            &caller("first-absence").actor().unwrap(),
            Some(acquisition),
        )
        .await
        .unwrap();
    opened(&service, &provider, &target).await;
    let lifetime = coordinator
        .active_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    let slot = service
        .inner
        .conversations
        .lock()
        .await
        .remove(&target)
        .unwrap();
    let first_actor =
        Initiator::Host(HostActor::new("person", "panel", "close-held-history").unwrap());
    let close = |cause, initiator| CloseCommand {
        lifetime: lifetime.clone(),
        cause,
        initiator,
        external_attachment: false,
        timeout: None,
    };
    let result = coordinator
        .end_lifetime(close(LifetimeCause::HostClose, first_actor.clone()))
        .await;
    assert!(
        matches!(
            result,
            Err(nessa_agent_ports::agent_execution::subagents::OwnershipFailure::Incomplete)
        ),
        "{result:?}"
    );
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closing)
    );
    assert_eq!(
        provider.close_calls.load(Ordering::SeqCst),
        0,
        "cold NotHeld is not physical cleanup"
    );
    service
        .inner
        .conversations
        .lock()
        .await
        .insert(target.clone(), slot);
    coordinator
        .end_lifetime(close(LifetimeCause::Deletion, Initiator::Runtime))
        .await
        .unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    assert_eq!(
        coordinator.close_cause(&lifetime),
        Some(LifetimeCause::HostClose)
    );
    assert_eq!(coordinator.close_initiator(&lifetime), Some(first_actor));
    retire(service, storage, metadata).await;
}

struct RootReadFault {
    inner: Arc<RecordStorage>,
    mode: AtomicUsize,
}
impl SessionStorage for RootReadFault {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.inner.open(id)
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        match self.mode.load(Ordering::SeqCst) {
            1 => Box::pin(async { Err(StorageError::CommittedReadUnavailable) }),
            mode @ (2 | 3) => Box::pin(async move {
                let (downloaded, completeness, freshness) = if mode == 2 {
                    (
                        1,
                        CommittedCompleteness::Partial,
                        CommittedFreshness::Current,
                    )
                } else {
                    (
                        0,
                        CommittedCompleteness::CompleteEmpty,
                        CommittedFreshness::Stale,
                    )
                };
                CommittedSession::new(
                    id,
                    "root-read-control".into(),
                    0,
                    downloaded,
                    1,
                    None,
                    CommittedStatus::new(completeness, freshness),
                )
                .map(Some)
            }),
            _ => self.inner.read_committed(id),
        }
    }
}

#[tokio::test]
async fn a_root_nonacquisition_receipt_cannot_replace_a_failed_history_read() {
    for mode in [1, 2, 3] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        let (ownership, built) = ownership_wiring(&root, true, 32, None);
        let mut fault_slot = None;
        let (service, storage, metadata) = fixture_saving_through_wired(
            &root,
            provider.clone(),
            in_process_environment().into(),
            crate::conversation_test_support::access_policy(),
            ProviderSessionErasers::default(),
            |storage| {
                let fault = Arc::new(RootReadFault {
                    inner: storage,
                    mode: AtomicUsize::new(mode),
                });
                fault_slot = Some(fault.clone());
                fault
            },
            |_, _| crate::application::ConversationWiring {
                ownership: Some(ownership),
                ..Default::default()
            },
        );
        let fault = fault_slot.unwrap();
        recover_owned(&service, &root).await;
        let coordinator = built.lock().unwrap().take().unwrap();
        let target = id();
        let acquisition = Arc::new(crate::application::service::OpeningResources::default());
        acquisition.completion.set(false).unwrap();
        service
            .ownership_gate(&target, &caller("bind").actor().unwrap(), Some(acquisition))
            .await
            .unwrap();
        let lifetime = coordinator
            .active_lifetime_for_session(&conversation_session(&target))
            .unwrap();
        let first_actor =
            Initiator::Host(HostActor::new("person", "panel", "read-failure").unwrap());
        let close = |initiator| CloseCommand {
            lifetime: lifetime.clone(),
            cause: LifetimeCause::HostClose,
            initiator,
            external_attachment: false,
            timeout: None,
        };
        let result = coordinator.end_lifetime(close(first_actor.clone())).await;
        assert!(
            matches!(
                result,
                Err(nessa_agent_ports::agent_execution::subagents::OwnershipFailure::Incomplete)
            ),
            "{result:?}"
        );
        assert_eq!(
            coordinator.lifetime_state(&lifetime),
            Some(LifetimeState::Closing)
        );
        fault.mode.store(0, Ordering::SeqCst);
        coordinator
            .end_lifetime(close(Initiator::Runtime))
            .await
            .unwrap();
        assert_eq!(
            coordinator.lifetime_state(&lifetime),
            Some(LifetimeState::Closed)
        );
        assert_eq!(coordinator.close_initiator(&lifetime), Some(first_actor));
        assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
        retire(service, storage, metadata).await;
    }
}

#[derive(Default)]
struct Places {
    taken: Mutex<Vec<ConversationId>>,
    withdrawn: AtomicUsize,
    from: Mutex<Vec<Option<PathBuf>>>,
    returned: Mutex<Option<ConversationId>>,
    meanwhile: Mutex<Option<EnvironmentFuture<'static, ()>>>,
}
impl OtherMachines for Places {
    fn admit(&self, ask: AskForPlace) -> EnvironmentFuture<'_, Result<PlacedThread, PlaceRefused>> {
        self.taken.lock().unwrap().push(ask.thread);
        self.from.lock().unwrap().push(ask.folder);
        let meanwhile = self.meanwhile.lock().unwrap().take();
        Box::pin(async {
            if let Some(meanwhile) = meanwhile {
                meanwhile.await;
            }
            Ok(PlacedThread {
                machine: "new".into(),
                branch: "nessa/one".into(),
                folder: "/away".into(),
            })
        })
    }
    fn withdraw<'a>(&'a self, thread: &'a ConversationId) -> EnvironmentFuture<'a, ()> {
        self.taken.lock().unwrap().retain(|taken| taken != thread);
        self.withdrawn.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {})
    }
    fn placed(&self, thread: &ConversationId) -> Result<Option<PlacedThread>, ConversationError> {
        let taken = self.taken.lock().unwrap().contains(thread);
        Ok(taken.then(|| PlacedThread {
            machine: "new".into(),
            branch: "nessa/one".into(),
            folder: "/away".into(),
        }))
    }
    fn own_folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        let returned = self.returned.lock().unwrap();
        Ok((returned.as_ref() == Some(chat)).then(|| "/returned".into()))
    }

    fn environment(
        &self,
        _: &ConversationId,
    ) -> Result<Option<Arc<dyn Environment>>, ConversationError> {
        Ok(None)
    }
}

#[tokio::test]
async fn spec_away_016_a_thread_that_is_refused_gives_its_place_back() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let places = Arc::new(Places::default());
    let (service, storage, metadata, _coordinator) = bound_fixture_bounded(
        &root,
        provider.clone(),
        Environments::new(in_process_environment(), Arc::new(FilePlaces::new(&root)))
            .with_other_machines(places.clone()),
        true,
        32,
        Some(2),
    )
    .await;
    let parent = id();
    opened(&service, &provider, &parent).await;
    let work = hold_turn(&service, &provider, &parent, "parent").await;
    let starts = |request: &'static str| {
        let (service, parent) = (service.clone(), parent.clone());
        async move {
            let requested = RequestedConversation {
                environment: Some("new".into()),
                ..RequestedConversation::default()
            };
            service
                .create_owned_thread(source(&parent, "parent", request), id(), requested)
                .await
        }
    };
    starts("first").await.unwrap();
    assert_eq!(places.withdrawn.load(Ordering::SeqCst), 0);
    let stops = {
        let (service, parent) = (service.clone(), parent.clone());
        async move {
            let storage = service.commands().unwrap();
            let stopped = service.stop_command(storage, parent, caller("stop"), "parent".into());
            stopped.await.unwrap();
        }
    };
    *places.meanwhile.lock().unwrap() = Some(Box::pin(stops));
    assert!(starts("second").await.is_err());
    assert_eq!(places.withdrawn.load(Ordering::SeqCst), 1);
    assert_eq!(places.taken.lock().unwrap().len(), 1);
    drop(work);
    retire(service, storage, metadata).await;
}

type Held = (oneshot::Sender<()>, oneshot::Receiver<()>);
struct OneCopy {
    chat: ConversationId,
    folder: PathBuf,
    asked: Mutex<Vec<AskForWork>>,
    held: Mutex<Option<Held>>,
    carries: Mutex<Option<WorkCarried>>,
    open: Mutex<Option<StillOpen>>,
    combined: Mutex<Vec<String>>,
    setup: Mutex<Option<ChatSetup>>,
    databases: Mutex<Option<ChatDatabases>>,
    set_back: Mutex<Vec<AskToSetBack>>,
    answered: Mutex<Vec<(ConversationId, String)>>,
}
impl WorkingCopies for OneCopy {
    fn start(&self, _: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        Box::pin(async { Ok(()) })
    }
    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        Ok(*chat == self.chat)
    }
    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        Ok((*chat == self.chat).then(|| self.folder.clone()))
    }
    fn databases(&self, chat: &ConversationId) -> Result<Option<ChatDatabases>, ConversationError> {
        let databases = self.databases.lock().unwrap().clone();
        Ok(databases.filter(|_| *chat == self.chat))
    }
    fn set_database_back(
        &self,
        ask: AskToSetBack,
    ) -> EnvironmentFuture<'_, Result<DatabaseOutcome, ConversationError>> {
        self.set_back.lock().unwrap().push(ask);
        Box::pin(async { Ok(DatabaseOutcome::Done) })
    }
    fn set_back_before(
        &self,
        ask: &AskToSetBack,
    ) -> Result<Option<DatabaseOutcome>, ConversationError> {
        let done = self.set_back.lock().unwrap();
        let is_before = done.iter().any(|one| one.request == ask.request);
        Ok(is_before.then_some(DatabaseOutcome::Done))
    }
    fn start_of_work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>> {
        Box::pin(async move {
            Ok((chat == self.chat).then(|| WorkStart {
                branch: "main".into(),
                base: "a".repeat(40),
            }))
        })
    }
    fn work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkInCopy>, ConversationError>> {
        Box::pin(async move {
            let still_open = self.open.lock().unwrap().clone();
            Ok((chat == self.chat).then(|| WorkInCopy {
                still_open,
                ..new_work()
            }))
        })
    }
    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkCarried, ConversationError>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(ask);
            let held = self.held.lock().unwrap().take();
            if let Some((began, goes_on)) = held {
                began.send(()).unwrap();
                goes_on.await.unwrap();
            }
            let carried = self.carries.lock().unwrap().take();
            Ok(carried.unwrap_or(WorkCarried::Is(WorkOutcome::Done)))
        })
    }
    fn asked_to_combine(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<AskedTurn>, ConversationError> {
        let open = self.open.lock().unwrap();
        let open = open.as_ref().filter(|_| *chat == self.chat);
        Ok(open.map(|open| open.asked.clone()))
    }
    fn person_wrote(
        &self,
        _: ConversationId,
        turn: AskedTurn,
    ) -> EnvironmentFuture<'_, Result<(), ConversationError>> {
        if let Some(open) = self.open.lock().unwrap().as_mut() {
            open.needs_press |= open.asked != turn;
        }
        Box::pin(async { Ok(()) })
    }
    fn add_combined(
        &self,
        _: ConversationId,
        over: String,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>> {
        Box::pin(async move {
            let mut open = self.open.lock().unwrap();
            if let Some(open) = open.as_mut() {
                if open.needs_press || !open.marked.is_empty() || !open.bare.is_empty() {
                    open.needs_press = true;
                    return Ok(WorkOutcome::NothingNew);
                }
            }
            self.combined.lock().unwrap().push(over);
            *open = None;
            Ok(WorkOutcome::Done)
        })
    }
    fn setups(&self) -> Option<&dyn ChatSetups> {
        Some(self)
    }
}

fn new_work() -> WorkInCopy {
    WorkInCopy {
        into: "main".into(),
        can_add: true,
        can_undo: false,
        still_open: None,
    }
}

struct AnyFolder(ConversationAgents);
impl ConversationAgentSource for AnyFolder {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        Box::pin(async move { self.0.resolve(agent).await.map(Some) })
    }
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        _: &'a str,
        _: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        self.resolve(agent)
    }
    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        _: &'a str,
        _: ConversationApprovalMode,
        _: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        self.resolve(agent)
    }
}

struct Family {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    places: Arc<Places>,
    copies: Arc<OneCopy>,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
    parent: ConversationId,
    copy: PathBuf,
    _directory: tempfile::TempDir,
}

impl Family {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        let places = Arc::new(Places::default());
        let parent = id();
        let copy = directory.path().join("copy");
        std::fs::create_dir(&copy).unwrap();
        let copies = Arc::new(OneCopy {
            chat: parent.clone(),
            folder: copy.clone(),
            asked: Mutex::default(),
            held: Mutex::default(),
            carries: Mutex::default(),
            open: Mutex::default(),
            combined: Mutex::default(),
            setup: Mutex::default(),
            databases: Mutex::default(),
            answered: Mutex::default(),
            set_back: Mutex::default(),
        });
        let agents = only(Arc::new(Provider::new(provider.clone())));
        let (ownership, _built) = ownership_wiring(&root, true, 32, None);
        let (service, storage, metadata) = fixture_in_with_agents_and_wiring(
            &root,
            ConversationAgents::from_source(
                [AgentId::CLAUDE].into(),
                AgentId::CLAUDE,
                Arc::new(AnyFolder(agents)),
            )
            .unwrap(),
            Environments::new(in_process_environment(), Arc::new(FilePlaces::new(&root)))
                .with_other_machines(places.clone())
                .with_working_copies(copies.clone()),
            |_, _| crate::application::ConversationWiring {
                ownership: Some(ownership),
                ..Default::default()
            },
        );
        recover_owned(&service, &root).await;
        opened(&service, &provider, &parent).await;
        Self {
            service,
            provider,
            places,
            copies,
            storage,
            metadata,
            parent,
            copy,
            _directory: directory,
        }
    }

    async fn starts_from(&self, turn: &str, thread: ConversationId) {
        let from = source(&self.parent, turn, "child");
        self.service
            .create_owned_thread(from, thread, RequestedConversation::default())
            .await
            .unwrap();
    }

    async fn starts(&self, request: &str, thread: ConversationId, environment: Option<&str>) {
        let requested = RequestedConversation {
            environment: environment.map(Into::into),
            ..RequestedConversation::default()
        };
        self.service
            .create_owned_thread(source(&self.parent, "parent", request), thread, requested)
            .await
            .unwrap();
    }

    async fn works_in(&self, chat: &ConversationId) -> ConversationFolder {
        self.service.conversation_folder(chat).await.unwrap()
    }

    async fn adds(&self, chat: &ConversationId) -> Result<WorkOutcome, ConversationError> {
        self.service
            .change_work(chat.clone(), caller("add"), WorkChange::Add)
            .await
    }

    async fn adds_when_all_are_idle(&self, chat: &ConversationId) {
        let done = tokio::time::timeout(TURN_HOLD_HANG, async {
            loop {
                match self.adds(chat).await {
                    Err(ConversationError::TurnRunning) => tokio::task::yield_now().await,
                    done => return done,
                }
            }
        });
        assert_eq!(done.await.unwrap().unwrap(), WorkOutcome::Done);
    }

    async fn end(self) {
        retire(self.service, self.storage, self.metadata).await;
    }
}

#[tokio::test]
async fn spec_chatbase_006_a_chats_threads_work_where_it_works() {
    let family = Family::new().await;
    let parent = family.parent.clone();
    let work = hold_turn(&family.service, &family.provider, &parent, "parent").await;
    let here = id();
    family.starts("here", here.clone(), None).await;
    family.starts("away", id(), Some("new")).await;
    assert_eq!(
        *family.places.from.lock().unwrap(),
        [Some(family.copy.clone())]
    );
    assert_eq!(
        family.works_in(&here).await,
        ConversationFolder::Folder(family.copy.clone())
    );
    *family.places.returned.lock().unwrap() = Some(parent.clone());
    for chat in [&parent, &here] {
        let returned = ConversationFolder::Folder("/returned".into());
        assert_eq!(family.works_in(chat).await, returned);
    }
    drop(work);
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_007_while_a_turn_runs() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    let work = hold_turn(service, &family.provider, parent, "parent").await;
    let child = id();
    family.starts("child", child.clone(), None).await;
    for chat in [parent, &child] {
        let refused = family.adds(chat).await;
        assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    }
    work.send(()).unwrap();
    family.adds_when_all_are_idle(parent).await;
    let work = hold_turn(service, &family.provider, &child, "child").await;
    for chat in [parent, &child] {
        let refused = family.adds(chat).await;
        assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    }
    work.send(()).unwrap();
    family.adds_when_all_are_idle(&child).await;
    let asked = family.copies.asked.lock().unwrap().clone();
    let added = AskForWork {
        chat: parent.clone(),
        change: WorkChange::Add,
        initiator: "person".into(),
        asked_in: parent.clone(),
        over: None,
    };
    let by_thread = AskForWork {
        asked_in: child,
        ..added.clone()
    };
    assert_eq!(asked, [added, by_thread]);
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_007_a_turn_that_starts_meanwhile_waits() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    let work = hold_turn(service, &family.provider, parent, "parent").await;
    let child = id();
    family.starts("child", child.clone(), None).await;
    work.send(()).unwrap();
    family.adds_when_all_are_idle(parent).await;
    for (adding, other) in [(parent, &child), (&child, parent)] {
        let (began, has_begun) = oneshot::channel();
        let (goes_on, waits) = oneshot::channel();
        *family.copies.held.lock().unwrap() = Some((began, waits));
        let (adds, chat) = (service.clone(), adding.clone());
        let add =
            tokio::spawn(
                async move { adds.change_work(chat, caller("add"), WorkChange::Add).await },
            );
        has_begun.await.unwrap();
        let turn = format!("late-{other}");
        let mut turn = std::pin::pin!(hold_turn(service, &family.provider, other, &turn));
        let early = tokio::time::timeout(Duration::from_millis(300), &mut turn).await;
        assert!(early.is_err());
        goes_on.send(()).unwrap();
        assert_eq!(add.await.unwrap().unwrap(), WorkOutcome::Done);
        turn.await.send(()).unwrap();
        family.adds_when_all_are_idle(parent).await;
    }
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_007_a_chat_that_stays_busy() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    let gates = service.inner.records.mode_changes();
    let busy = gates.lock(parent).await;
    let refused = family.adds(parent).await;
    assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    assert!(family.copies.asked.lock().unwrap().is_empty());
    drop(busy);
    family.adds_when_all_are_idle(parent).await;
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_007_a_chat_that_is_deleted_meanwhile() {
    for by_thread in [false, true] {
        let family = Family::new().await;
        let (service, parent) = (&family.service, &family.parent);
        let work = hold_turn(service, &family.provider, parent, "parent").await;
        let child = id();
        family.starts("child", child.clone(), None).await;
        work.send(()).unwrap();
        family.adds_when_all_are_idle(parent).await;
        family.copies.asked.lock().unwrap().clear();
        let asking = if by_thread { &child } else { parent };
        let gate = service.inner.records.mode_changes().lock(parent).await;
        let mut delete = Box::pin(service.delete(parent.clone(), caller("delete")));
        let mut add = Box::pin(family.adds(asking));
        let early = tokio::time::timeout(Duration::from_millis(300), &mut delete).await;
        assert!(early.is_err());
        let early = tokio::time::timeout(Duration::from_millis(300), &mut add).await;
        assert!(early.is_err());
        drop(gate);
        let (_deleted, added) = tokio::join!(delete, add);
        assert!(
            matches!(added, Err(ConversationError::Deleted)),
            "{added:?}"
        );
        assert!(family.copies.asked.lock().unwrap().is_empty());
        family.end().await;
    }
}

#[tokio::test]
async fn spec_chatwork_007_a_chat_that_moves_away_meanwhile() {
    let family = Family::new().await;
    let gates = family.service.inner.records.mode_changes();
    let gate = gates.lock(&family.parent).await;
    let mut add = Box::pin(family.adds(&family.parent));
    let early = tokio::time::timeout(Duration::from_millis(300), &mut add).await;
    assert!(early.is_err());
    *family.places.returned.lock().unwrap() = Some(family.parent.clone());
    drop(gate);
    assert_eq!(add.await.unwrap(), WorkOutcome::NoWorktree);
    assert!(family.copies.asked.lock().unwrap().is_empty());
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_010_a_chats_changes_name_its_start() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    let work = hold_turn(service, &family.provider, parent, "parent").await;
    let child = id();
    family.starts("child", child.clone(), None).await;
    let start = ComparedWith {
        branch: "main".into(),
        base: ObjectId::parse(&"a".repeat(40)).unwrap(),
    };
    for chat in [parent, &child] {
        let with = service.compared_with(chat, &family.copy).await.unwrap();
        assert_eq!(with, Some(start.clone()));
    }
    let elsewhere = service.compared_with(parent, Path::new("/returned"));
    assert_eq!(elsewhere.await.unwrap(), None);
    let (stranger, copy) = (id(), &family.copy);
    let with = service.compared_with(&stranger, copy).await.unwrap();
    assert_eq!(with, None);
    work.send(()).unwrap();
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_009_only_the_owner_asks() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    let mut other = caller("other");
    other.principal_id = PrincipalId::new("other").unwrap();
    assert!(service.work(parent, &other).await.is_err());
    let refused = service.change_work(parent.clone(), other, WorkChange::Undo);
    assert!(refused.await.is_err());
    assert!(family.copies.asked.lock().unwrap().is_empty());
    let mine = service.work(parent, &caller("look")).await.unwrap();
    let new = WorkStanding {
        into: "main".into(),
        can_add: true,
        can_undo: false,
        combining: false,
        unsolved: Vec::new(),
    };
    assert_eq!(mine, Some(new));
    family.end().await;
}

#[tokio::test]
async fn spec_chatwork_007_work_that_is_not_on_this_machine() {
    let family = Family::new().await;
    *family.places.returned.lock().unwrap() = Some(family.parent.clone());
    let done = family.adds(&family.parent).await.unwrap();
    assert_eq!(done, WorkOutcome::NoWorktree);
    let stands = family.service.work(&family.parent, &caller("look")).await;
    assert_eq!(stands.unwrap(), None);
    assert!(family.copies.asked.lock().unwrap().is_empty());
    family.end().await;
}

mod combining;
mod setups;
mod thread_places;

#[tokio::test]
async fn spec_away_016_one_too_many_gets_no_place() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let places = Arc::new(Places::default());
    let (service, storage, metadata, _coordinator) = bound_fixture_bounded(
        &root,
        provider.clone(),
        Environments::new(in_process_environment(), Arc::new(FilePlaces::new(&root)))
            .with_other_machines(places.clone()),
        true,
        32,
        Some(1),
    )
    .await;
    let parent = id();
    opened(&service, &provider, &parent).await;
    let work = hold_turn(&service, &provider, &parent, "parent").await;
    let starts = |request: &'static str| {
        let (service, parent) = (service.clone(), parent.clone());
        async move {
            let requested = RequestedConversation {
                environment: Some("new".into()),
                ..RequestedConversation::default()
            };
            let from = source(&parent, "parent", request);
            service.create_owned_thread(from, id(), requested).await
        }
    };
    starts("first").await.unwrap();
    let refused = starts("second").await;
    assert!(
        matches!(
            refused,
            Err(CreationFailure::Target(ConversationError::ThreadLimit))
        ),
        "{refused:?}"
    );
    assert_eq!(places.from.lock().unwrap().len(), 1);
    assert_eq!(places.withdrawn.load(Ordering::SeqCst), 0);
    drop(work);
    retire(service, storage, metadata).await;
}
