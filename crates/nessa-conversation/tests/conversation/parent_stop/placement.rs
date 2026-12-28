use super::*;
use crate::application::{
    AgentPlace, AskForBase, AskForPlace, BaseRefused, ConversationAgentFuture,
    ConversationAgentSource, ConversationAgents, ConversationFolder, ConversationPlaces,
    Environments, OtherMachines, PlaceRefused, PlacedThread, PlacementError, WorkingCopies,
};
use crate::infrastructure::{in_process_environment, FilePlaces};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedCompleteness, CommittedFreshness, CommittedSession, CommittedStatus, SessionStorage,
    SessionStorageLease, StorageFuture,
};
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
}
impl OtherMachines for Places {
    fn admit(&self, ask: AskForPlace) -> EnvironmentFuture<'_, Result<PlacedThread, PlaceRefused>> {
        self.taken.lock().unwrap().push(ask.thread);
        self.from.lock().unwrap().push(ask.folder);
        Box::pin(async {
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
            service
                .create_owned_thread(source(&parent, "parent", request), id(), requested)
                .await
        }
    };
    starts("first").await.unwrap();
    assert_eq!(places.withdrawn.load(Ordering::SeqCst), 0);
    let refused = starts("second").await;
    assert!(
        matches!(
            refused,
            Err(CreationFailure::Target(ConversationError::ThreadLimit))
        ),
        "{refused:?}"
    );
    assert_eq!(places.withdrawn.load(Ordering::SeqCst), 1);
    assert_eq!(places.taken.lock().unwrap().len(), 1);
    drop(work);
    retire(service, storage, metadata).await;
}

struct OneCopy(ConversationId, PathBuf);
impl WorkingCopies for OneCopy {
    fn start(&self, _: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        Box::pin(async { Ok(()) })
    }
    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        Ok(*chat == self.0)
    }
    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        Ok((*chat == self.0).then(|| self.1.clone()))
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

#[tokio::test]
async fn spec_chatbase_006_a_chats_threads_work_where_it_works() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let places = Arc::new(Places::default());
    let parent = id();
    let copy = directory.path().join("copy");
    std::fs::create_dir(&copy).unwrap();
    let copies = OneCopy(parent.clone(), copy.clone());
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
            .with_working_copies(Arc::new(copies)),
        |_, _| crate::application::ConversationWiring {
            ownership: Some(ownership),
            ..Default::default()
        },
    );
    recover_owned(&service, &root).await;
    opened(&service, &provider, &parent).await;
    let work = hold_turn(&service, &provider, &parent, "parent").await;
    let start = |request: &'static str, thread: ConversationId, environment: Option<String>| {
        let (service, from) = (service.clone(), source(&parent, "parent", request));
        let requested = RequestedConversation {
            environment,
            ..RequestedConversation::default()
        };
        async move { service.create_owned_thread(from, thread, requested).await }
    };
    let here = id();
    start("here", here.clone(), None).await.unwrap();
    let away = start("away", id(), Some("new".into())).await;
    away.unwrap();
    assert_eq!(*places.from.lock().unwrap(), [Some(copy.clone())]);
    let works_in = |chat| {
        let service = service.clone();
        async move { service.conversation_folder(&chat).await.unwrap() }
    };
    assert_eq!(
        works_in(here.clone()).await,
        ConversationFolder::Folder(copy)
    );
    *places.returned.lock().unwrap() = Some(parent.clone());
    for chat in [parent, here] {
        let returned = ConversationFolder::Folder("/returned".into());
        assert_eq!(works_in(chat).await, returned);
    }
    drop(work);
    retire(service, storage, metadata).await;
}
