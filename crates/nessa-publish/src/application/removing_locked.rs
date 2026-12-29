use nessa_cloud_contract::PageRole;
use nessa_cloud_sealing::random_id;

use super::{Caller, ChangeAsk, Pages, Session};
use crate::domain::{Page, PageProblem};

const MOST_LISTS: usize = 500;

impl Pages {
    pub async fn locked_pages_of(&self, account: &str) -> Result<Vec<Page>, PageProblem> {
        let session = self.session_as(account).await?;
        let mut locked = Vec::new();
        for page in self.every_page(&session).await? {
            if page.locked && self.is_mine(&session, &page).await? {
                locked.push(page);
            }
        }
        Ok(locked)
    }

    pub async fn delete_locked(
        &self,
        caller: &Caller,
        account: &str,
        page: &str,
        revision: u64,
    ) -> Result<(), PageProblem> {
        self.session_as(account).await?;
        let request = random_id(self.world.entropy.as_ref(), "request_")
            .map_err(|_| PageProblem::Unavailable)?;
        let ask = ChangeAsk {
            request,
            page: page.to_owned(),
            change: revision,
        };
        match self.delete(caller, &ask).await {
            Ok(()) | Err(PageProblem::PageNotFound) => Ok(()),
            Err(problem) => Err(problem),
        }
    }

    async fn session_as(&self, account: &str) -> Result<Session, PageProblem> {
        let session = self.session().await?;
        if session.account.id == account {
            Ok(session)
        } else {
            Err(PageProblem::NotConnected)
        }
    }

    async fn every_page(&self, session: &Session) -> Result<Vec<Page>, PageProblem> {
        let (mut pages, mut after) = (Vec::new(), None::<String>);
        for _ in 0..MOST_LISTS {
            let listed = self.read(session.pages.list_pages(after.as_deref()));
            let listed = listed.await?;
            pages.extend(listed.items);
            match listed.next {
                Some(next) => after = Some(next),
                None => return Ok(pages),
            }
        }
        Err(PageProblem::Unavailable)
    }

    async fn is_mine(&self, session: &Session, page: &Page) -> Result<bool, PageProblem> {
        match self.read(session.pages.live_page(&page.page)).await {
            Ok(live) => Ok(live.role == Some(PageRole::Owner)),
            Err(PageProblem::PageNotFound) => Ok(false),
            Err(problem) => Err(problem),
        }
    }
}
