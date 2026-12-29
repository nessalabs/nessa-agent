use async_trait::async_trait;
use tokio::sync::watch;

use crate::domain::{Bookmarks, ItemId, Owner};

use super::service::{By, ChangeProblem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub revision: u64,
    pub bookmarks: Bookmarks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub asked: String,
    pub revision: u64,
    pub held: Vec<(ItemId, ItemId)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decided {
    Already(Recorded),
    Keep {
        bookmarks: Bookmarks,
        record: Recorded,
        journal: String,
    },
}

pub type Decides =
    Box<dyn FnOnce(&Kept, Option<Recorded>) -> Result<Decided, ChangeProblem> + Send>;

#[async_trait]
pub trait BookmarkStore: Send + Sync {
    fn changes(&self) -> watch::Receiver<u64>;

    async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem>;

    async fn change(
        &self,
        owner: &Owner,
        by: &By,
        decides: Decides,
    ) -> Result<Recorded, ChangeProblem>;
}
