use super::*;
use crate::application::{ArtifactListingStore, ConversationError, ConversationFuture};
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactId, SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Notify;

const CHAT: &str = "6f1c2c9e-5a0b-4b5e-9a39-7c2f1d0e8b11";

#[derive(Default)]
struct Marks {
    owed: Mutex<HashMap<String, i64>>,
    last: AtomicUsize,
    fail: AtomicBool,
}

impl ArtifactListingStore for Marks {
    fn owe(&self, conversation: &str) -> ConversationFuture<'_, OwedToken> {
        let conversation = conversation.to_owned();
        Box::pin(async move {
            if self.fail.load(Ordering::SeqCst) {
                return Err(ConversationError::Metadata);
            }
            let token = self.last.fetch_add(1, Ordering::SeqCst) as i64 + 1;
            self.owed.lock().unwrap().insert(conversation, token);
            Ok(OwedToken(token))
        })
    }
    fn owed_token(&self, conversation: &str) -> ConversationFuture<'_, Option<OwedToken>> {
        let token = self
            .owed
            .lock()
            .unwrap()
            .get(conversation)
            .copied()
            .map(OwedToken);
        Box::pin(async move { Ok(token) })
    }
    fn owed(&self) -> ConversationFuture<'_, Vec<String>> {
        let owed = self.owed.lock().unwrap().keys().cloned().collect();
        Box::pin(async move { Ok(owed) })
    }
    fn owed_first(&self, limit: usize) -> ConversationFuture<'_, Vec<String>> {
        let owed = self
            .owed
            .lock()
            .unwrap()
            .keys()
            .take(limit)
            .cloned()
            .collect();
        Box::pin(async move { Ok(owed) })
    }
    fn replace(
        &self,
        _: &str,
        _: Vec<ListedArtifact>,
        _: OwedToken,
    ) -> ConversationFuture<'_, Replaced> {
        Box::pin(async { Ok(Replaced::Cleared) })
    }
    fn seed(&self, _: Vec<String>) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn owe_listed(&self, _: Vec<String>) -> ConversationFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn incarnation(&self) -> ConversationFuture<'_, String> {
        Box::pin(async { Ok(String::new()) })
    }
    fn walk(&self, _: Walk) -> ConversationFuture<'_, Vec<WalkedRow>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn chat_facets(
        &self,
        _: Option<String>,
        _: KindsBound,
    ) -> ConversationFuture<'_, Option<Vec<ChatFacets>>> {
        Box::pin(async { Ok(Some(Vec::new())) })
    }
    fn locate(&self, _: &str) -> ConversationFuture<'_, Option<Located>> {
        Box::pin(async { Ok(None) })
    }
    fn mark_opened(&self, _: OpenedMark) -> ConversationFuture<'_, Marked> {
        Box::pin(async { Ok(Marked::NotListed) })
    }
}

struct Inner {
    marks: Arc<Marks>,
    writes: Mutex<Vec<(&'static str, bool)>>,
    entered: Notify,
    gate: Option<Arc<Notify>>,
}

impl Inner {
    fn new(marks: Arc<Marks>, gate: Option<Arc<Notify>>) -> Arc<Self> {
        Arc::new(Self {
            marks,
            writes: Mutex::new(Vec::new()),
            entered: Notify::new(),
            gate,
        })
    }
    async fn write(&self, what: &'static str) -> Result<(), StorageError> {
        let owed = self.marks.owed.lock().unwrap().contains_key(CHAT);
        self.writes.lock().unwrap().push((what, owed));
        self.entered.notify_one();
        if let Some(gate) = &self.gate {
            gate.notified().await;
        }
        Err(StorageError::Io("inner write recorded".into()))
    }
}

struct InnerStorage(Arc<Inner>);
struct InnerLease(Arc<Inner>);

impl SessionStorage for InnerStorage {
    fn open(&self, _: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        let inner = self.0.clone();
        Box::pin(async move { Ok(Box::new(InnerLease(inner)) as Box<dyn SessionStorageLease>) })
    }
    fn discard_unreadable(&self, _: SessionId) -> StorageFuture<'_, ()> {
        Box::pin(self.0.write("discard"))
    }
}

impl SessionStorageLease for InnerLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        Box::pin(async { Err(StorageError::Io("not loaded here".into())) })
    }
    fn save_changes(
        &self,
        _: SessionSaveGeneration,
        _: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let inner = self.0.clone();
        Box::pin(async move {
            inner.write("save").await?;
            unreachable!("the recording write always fails")
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        Box::pin(self.0.write("erase"))
    }
}

struct World {
    marks: Arc<Marks>,
    inner: Arc<Inner>,
    index: Arc<ArtifactListingIndex>,
    storage: ListingStorage,
}

fn world(gate: Option<Arc<Notify>>) -> World {
    let marks = Arc::new(Marks::default());
    let inner = Inner::new(marks.clone(), gate);
    let index = ArtifactListingIndex::new(marks.clone(), Box::new(|| false));
    let storage = ListingStorage::new(Arc::new(InnerStorage(inner.clone())), index.clone());
    World {
        marks,
        inner,
        index,
        storage,
    }
}

fn binding() -> SessionSaveGeneration {
    SessionSaveGeneration::snapshot(SessionId::new(CHAT).unwrap(), [1; 16], 0)
}

fn removal() -> Vec<SessionSaveUnit> {
    vec![SessionSaveUnit::new(vec![SessionChange::ArtifactRemoved {
        artifact: ArtifactId::from_bytes([7; 16]),
        actor: ActionContext::new("person", "surface", "action").unwrap(),
    }])
    .unwrap()]
}

fn other() -> Vec<SessionSaveUnit> {
    vec![
        SessionSaveUnit::new(vec![SessionChange::ArtifactCommentsRemoved(
            ArtifactId::from_bytes([7; 16]),
        )])
        .unwrap(),
    ]
}

async fn lease(world: &World) -> Box<dyn SessionStorageLease> {
    world
        .storage
        .open(SessionId::new(CHAT).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn spec_library_002_a_write_that_can_change_artifacts_is_marked_owed_before_it_runs() {
    let world = world(None);
    let lease = lease(&world).await;
    let _ = lease.save_changes(binding(), other()).await;
    assert_eq!(*world.inner.writes.lock().unwrap(), [("save", false)]);
    assert!(
        world.marks.owed.lock().unwrap().is_empty(),
        "no artifact change, no mark"
    );

    let _ = lease.save_changes(binding(), removal()).await;
    let _ = lease.erase().await;
    let _ = world
        .storage
        .discard_unreadable(SessionId::new(CHAT).unwrap())
        .await;
    assert_eq!(
        *world.inner.writes.lock().unwrap(),
        [
            ("save", false),
            ("save", true),
            ("erase", true),
            ("discard", true)
        ],
        "each write that can change artifacts began with its chat owed"
    );
    assert_eq!(
        world.marks.last.load(Ordering::SeqCst),
        3,
        "one fresh token each"
    );
}

#[tokio::test]
async fn spec_library_002_a_write_whose_owed_mark_fails_is_refused_and_never_runs() {
    let world = world(None);
    world.marks.fail.store(true, Ordering::SeqCst);
    let lease = lease(&world).await;
    assert!(matches!(
        lease.save_changes(binding(), removal()).await,
        Err(StorageError::Io(_))
    ));
    assert!(matches!(lease.erase().await, Err(StorageError::Io(_))));
    assert!(matches!(
        world
            .storage
            .discard_unreadable(SessionId::new(CHAT).unwrap())
            .await,
        Err(StorageError::Io(_))
    ));
    assert!(
        world.inner.writes.lock().unwrap().is_empty(),
        "the snapshot is never written past what the listing knows it owes"
    );
}

#[tokio::test]
async fn spec_library_002_the_chat_lock_is_held_until_the_write_ends_though_its_caller_left() {
    let gate = Arc::new(Notify::new());
    let world = world(Some(gate.clone()));
    let lease = lease(&world).await;
    let entered = world.inner.entered.notified();
    let save = tokio::spawn(async move {
        let _ = lease.save_changes(binding(), removal()).await;
    });
    entered.await;
    save.abort();
    let _ = save.await;
    assert!(
        tokio::time::timeout(Duration::from_millis(100), world.index.lock(CHAT))
            .await
            .is_err(),
        "a drain cannot read while the abandoned save still runs"
    );
    gate.notify_one();
    let guard = tokio::time::timeout(Duration::from_secs(5), world.index.lock(CHAT))
        .await
        .expect("the lock is let go once the save ends");
    drop(guard);
}
