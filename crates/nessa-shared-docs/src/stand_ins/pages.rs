use crate::application::{NotKnown, Shared, SharedPages};
use async_trait::async_trait;
use std::sync::{Mutex, PoisonError};
use tokio::sync::watch;

#[derive(Default)]
pub struct StandInPages {
    list: Mutex<Option<Vec<Shared>>>,
    changes: watch::Sender<()>,
}

impl StandInPages {
    pub fn set(&self, shared: Option<Vec<Shared>>) {
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = shared;
        self.changes.send_replace(());
    }
}

#[async_trait]
impl SharedPages for StandInPages {
    async fn shared(&self) -> Result<Vec<Shared>, NotKnown> {
        let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
        list.clone().ok_or(NotKnown)
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }
}
