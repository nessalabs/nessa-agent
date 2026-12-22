use super::{Fault, Faults};
use crate::application::CopiesStore;
use crate::domain::{
    AccountStanding, ByPerson, CopyEvent, Id, Item, KeptItem, LeaveOut, Place, Refused, Standing,
    StoreProblem,
};
use async_trait::async_trait;
use nessa_sync::publishing::application::{Changed, Facts};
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
        change: Changed<Standing, ByPerson>,
        facts: Facts,
    ) -> Result<u64, StoreProblem> {
        self.call(self.store.change_standing(change, facts)).await
    }

    async fn was_asked(
        &self,
        by: &ByPerson,
        request: &str,
        what: &str,
    ) -> Result<bool, StoreProblem> {
        self.call(self.store.was_asked(by, request, what)).await
    }

    async fn item(&self, account: &Id, artifact: &Id) -> Result<KeptItem, StoreProblem> {
        self.call(self.store.item(account, artifact)).await
    }

    async fn items(
        &self,
        account: &Id,
        after: Option<&Id>,
        most: usize,
    ) -> Result<Vec<KeptItem>, StoreProblem> {
        let page = self.call(self.store.items(account, after, most)).await?;
        self.largest_page.fetch_max(page.len(), Ordering::Relaxed);
        Ok(page)
    }

    async fn write_item(
        &self,
        account: &Id,
        run: u64,
        change: Changed<Item, ByPerson>,
    ) -> Result<u64, StoreProblem> {
        self.call(self.store.write_item(account, run, change)).await
    }

    async fn leave_out(&self, wish: LeaveOut) -> Result<(), StoreProblem> {
        self.call(self.store.leave_out(wish)).await
    }

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem> {
        self.call(self.store.saw(place, revision)).await
    }

    async fn refused(&self, refused: Refused) -> Result<(), StoreProblem> {
        self.call(self.store.refused(refused)).await
    }

    async fn seen(
        &self,
        account: &Id,
        gateway: &Id,
        artifacts: &[Id],
    ) -> Result<Vec<(Id, u64)>, StoreProblem> {
        self.call(self.store.seen(account, gateway, artifacts))
            .await
    }

    async fn events(&self, account: &str) -> Result<Vec<CopyEvent>, StoreProblem> {
        self.store.events(account).await
    }
}
