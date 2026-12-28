use crate::application::{JoinedPeople, NotKnown, PagePeople, Shared, SharedNow, SharedPages};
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
            owner: Some("ana".into()),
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
    list: Mutex<Option<SharedNow>>,
    changes: watch::Sender<()>,
}

impl StandInPages {
    pub fn set(&self, shared: Option<Vec<Shared>>) {
        self.set_now(shared.map(SharedNow::from));
    }

    pub fn set_now(&self, shared: Option<SharedNow>) {
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = shared;
        self.changes.send_replace(());
    }
}

#[async_trait]
impl SharedPages for StandInPages {
    async fn shared(&self) -> Result<SharedNow, NotKnown> {
        let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
        list.clone().ok_or(NotKnown)
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }
}
