use crate::application::{JoinedPeople, NotKnown, PagePeople, SharedDoc, SharedPages};
use async_trait::async_trait;
use std::sync::{Mutex, PoisonError};
use tokio::sync::watch;

#[derive(Default)]
pub struct StandInPeople {
    list: Mutex<Option<JoinedPeople>>,
}

impl StandInPeople {
    pub fn set(&self, joined: Option<&[&str]>, still_invited: usize) {
        let list = joined.map(|joined| JoinedPeople {
            accounts: joined.iter().map(|one| (*one).to_owned()).collect(),
            still_invited,
        });
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = list;
    }
}

#[async_trait]
impl PagePeople for StandInPeople {
    async fn joined(&self, _page: &str) -> Result<JoinedPeople, NotKnown> {
        let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
        list.clone().ok_or(NotKnown)
    }
}

#[derive(Default)]
pub struct StandInPages {
    list: Mutex<Option<Vec<SharedDoc>>>,
    changes: watch::Sender<u64>,
}

impl StandInPages {
    pub fn set(&self, shared: Option<Vec<SharedDoc>>) {
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = shared;
        self.changes.send_modify(|times| *times += 1);
    }
}

#[async_trait]
impl SharedPages for StandInPages {
    async fn shared(&self) -> Result<Vec<SharedDoc>, NotKnown> {
        let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
        list.clone().ok_or(NotKnown)
    }

    fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}
