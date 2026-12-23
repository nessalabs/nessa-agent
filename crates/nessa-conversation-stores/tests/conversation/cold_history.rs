use crate::application::conversation_session;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    CommittedFreshness, CommittedSession, SessionChange, SessionSaveUnit, SessionStorage,
    SessionStorageLease, StorageFuture,
};
use nessa_sdk::domain::agent_execution::sessions::{
    ExecutionSessionId, ProviderContext, SessionId,
};
use nessa_sdk::infrastructure::session_storage::RecordStorage;
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::sync::RwLock;

pub struct ColdHistory {
    root: PathBuf,
    records: RwLock<RecordStorage>,
    reads: Mutex<Vec<CommittedSession>>,
}

impl ColdHistory {
    pub fn new(root: PathBuf) -> Self {
        Self {
            records: RwLock::new(RecordStorage::new(&root).unwrap()),
            root,
            reads: Mutex::default(),
        }
    }

    pub async fn extend(&self, id: &ConversationId) {
        let lease = self.open(conversation_session(id)).await.unwrap();
        let loaded = lease.load().await.unwrap();
        let snapshot = loaded.snapshot().unwrap();
        let mut context = snapshot.provider_context.clone();
        let units = (0..300)
            .map(|index| {
                let after = ProviderContext::recorded_after(
                    ExecutionSessionId::new(format!("earlier-{index}")).unwrap(),
                    snapshot.invocations.len(),
                );
                SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                    before: std::mem::replace(&mut context, after.clone()),
                    after,
                }])
                .unwrap()
            })
            .collect();
        lease
            .save_changes(loaded.binding().clone(), units)
            .await
            .unwrap();
    }

    pub async fn restart(&self) {
        let mut records = self.records.write().await;
        records.shutdown().await.unwrap();
        *records = RecordStorage::new(&self.root).unwrap();
        self.reads.lock().unwrap().clear();
    }

    pub fn first_prefix(&self) -> CommittedSession {
        let reads = self.reads.lock().unwrap();
        let first = &reads[0];
        assert_eq!(first.status().freshness(), CommittedFreshness::Stale);
        assert!(first.downloaded() < first.observed_head());
        assert!(reads
            .iter()
            .skip(1)
            .any(|read| read.position() >= first.observed_head()));
        first.clone()
    }
}

impl SessionStorage for ColdHistory {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move { self.records.read().await.open(id).await })
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async move { self.records.read().await.open_existing(id).await })
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        Box::pin(async move {
            let read = self.records.read().await.read_committed(id).await?;
            if let Some(committed) = &read {
                self.reads.lock().unwrap().push(committed.clone());
            }
            Ok(read)
        })
    }
    fn shutdown(&self) -> StorageFuture<'_, ()> {
        Box::pin(async move { self.records.read().await.shutdown().await })
    }
}
