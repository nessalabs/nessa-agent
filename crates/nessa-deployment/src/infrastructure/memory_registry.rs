use crate::application::{
    Applied, ChangeNotify, RegistryError, RegistryScope, RegistryStore, Revision, StoredDocument,
};
use crate::Epoch;
use std::{
    collections::HashMap,
    sync::{mpsc, Mutex, MutexGuard},
};

#[derive(Default)]
pub struct MemoryRegistry {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    fence: u64,
    documents: HashMap<RegistryScope, StoredDocument>,
    subscribers: HashMap<RegistryScope, Vec<mpsc::Sender<Revision>>>,
}

impl MemoryRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl RegistryStore for MemoryRegistry {
    fn raise(&self, epoch: Epoch) -> Result<(), RegistryError> {
        let mut state = self.state();
        if epoch.against(state.fence) == crate::Fenced::Deposed {
            return Err(RegistryError::Deposed);
        }
        state.fence = epoch.get();
        Ok(())
    }

    fn load(&self, scope: &RegistryScope) -> Result<Option<StoredDocument>, RegistryError> {
        Ok(self.state().documents.get(scope).cloned())
    }

    fn apply(
        &self,
        epoch: Epoch,
        scope: &RegistryScope,
        expected: Option<Revision>,
        body: &[u8],
    ) -> Result<Applied, RegistryError> {
        let mut state = self.state();
        if epoch.against(state.fence) == crate::Fenced::Deposed {
            return Ok(Applied::Deposed);
        }
        let current = state.documents.get(scope).map(|document| document.revision);
        if current != expected {
            return Ok(Applied::Conflict);
        }
        let revision = Revision::new(current.map_or(1, |revision| revision.get() + 1));
        state.documents.insert(
            scope.clone(),
            StoredDocument {
                revision,
                body: body.to_vec(),
            },
        );
        if let Some(subscribers) = state.subscribers.get_mut(scope) {
            subscribers.retain(|subscriber| subscriber.send(revision).is_ok());
        }
        Ok(Applied::Committed(revision))
    }
}

impl ChangeNotify for MemoryRegistry {
    fn subscribe(&self, scope: &RegistryScope) -> mpsc::Receiver<Revision> {
        let (sender, receiver) = mpsc::channel();
        self.state()
            .subscribers
            .entry(scope.clone())
            .or_default()
            .push(sender);
        receiver
    }
}
