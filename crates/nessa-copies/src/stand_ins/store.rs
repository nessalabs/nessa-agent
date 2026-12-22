use super::{Fault, Faults};
use crate::application::CopiesStore;
use crate::domain::{
    AccountStanding, CopyEvent, CopyNote, CopyRequest, Item, Place, Refused, StandingChange,
    StoreProblem,
};
use async_trait::async_trait;
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct FaultyStore<Store> {
    pub faults: Faults,
    pub store: Store,
    pub largest_page: AtomicUsize,
}

impl<Store: CopiesStore> FaultyStore<Store> {
    async fn call<T>(
        &self,
        work: impl Future<Output = Result<T, StoreProblem>> + Send,
    ) -> Result<T, StoreProblem> {
        let broken = || Err(StoreProblem::Unavailable("stand-in".into()));
        match self.faults.next().await {
            None => work.await,
            Some(Fault::HangAfter) => {
                let _ = work.await;
                std::future::pending().await
            }
            Some(Fault::LoseAnswer | Fault::ArriveLate) => {
                let _ = work.await;
                broken()
            }
            Some(_) => broken(),
        }
    }
}

#[async_trait]
impl<Store: CopiesStore> CopiesStore for FaultyStore<Store> {
    async fn standings(&self) -> Result<Vec<AccountStanding>, StoreProblem> {
        self.call(self.store.standings()).await
    }

    async fn change_standing(
        &self,
        change: StandingChange,
    ) -> Result<AccountStanding, StoreProblem> {
        self.call(self.store.change_standing(change)).await
    }

    async fn was_asked(&self, request: &CopyRequest) -> Result<bool, StoreProblem> {
        self.call(self.store.was_asked(request)).await
    }

    async fn item(&self, account: &str, artifact: &str) -> Result<Item, StoreProblem> {
        self.call(self.store.item(account, artifact)).await
    }

    async fn items(
        &self,
        account: &str,
        after: Option<&str>,
        most: usize,
    ) -> Result<Vec<Item>, StoreProblem> {
        let page = self.call(self.store.items(account, after, most)).await?;
        self.largest_page.fetch_max(page.len(), Ordering::Relaxed);
        Ok(page)
    }

    async fn write_item(
        &self,
        account: &str,
        run: u64,
        item: &Item,
        copied_at_ms: Option<u64>,
        note: Option<CopyNote>,
    ) -> Result<(), StoreProblem> {
        self.call(
            self.store
                .write_item(account, run, item, copied_at_ms, note),
        )
        .await
    }

    async fn leave_out(
        &self,
        account: &str,
        artifact: &str,
        left_out: bool,
        note: CopyNote,
        request: CopyRequest,
    ) -> Result<(), StoreProblem> {
        self.call(
            self.store
                .leave_out(account, artifact, left_out, note, request),
        )
        .await
    }

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem> {
        self.call(self.store.saw(place, revision)).await
    }

    async fn refused(&self, refused: Refused) -> Result<(), StoreProblem> {
        self.call(self.store.refused(refused)).await
    }

    async fn seen(&self, place: &Place) -> Result<Option<u64>, StoreProblem> {
        self.call(self.store.seen(place)).await
    }

    async fn made(
        &self,
        place: &Place,
        revision: u64,
        instead_of: Option<u64>,
    ) -> Result<(), StoreProblem> {
        self.call(self.store.made(place, revision, instead_of))
            .await
    }

    async fn newest_seen(
        &self,
        owner: &str,
        gateway: &str,
    ) -> Result<HashMap<String, u64>, StoreProblem> {
        self.call(self.store.newest_seen(owner, gateway)).await
    }

    async fn events(&self, account: &str) -> Result<Vec<CopyEvent>, StoreProblem> {
        self.store.events(account).await
    }
}
