use crate::application::{JoinedPeople, NotKnown, PagePeople};
use async_trait::async_trait;
use std::sync::{Mutex, PoisonError};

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
