use nessa_cloud_contract::PageRole;
use nessa_cloud_sealing::random_id;

use super::{Caller, ChangeAsk, Pages, Session};
use crate::domain::{Page, PageProblem};

const MOST_LISTS: usize = 500;

impl Pages {
    pub async fn delete_every_locked(
        &self,
        caller: &Caller,
        account: &str,
    ) -> Result<(), PageProblem> {
        let session = self.session().await?;
        if session.account.id != account {
            return Err(PageProblem::NotConnected);
        }
        let mut locked = Vec::new();
        for page in self.every_page(&session).await? {
            if page.locked && self.is_mine(&session, &page).await? {
                locked.push(page);
            }
        }
        for page in locked {
            let request = random_id(self.world.entropy.as_ref(), "request_")
                .map_err(|_| PageProblem::Unavailable)?;
            let ask = ChangeAsk {
                request,
                page: page.page,
                change: page.revision,
            };
            self.delete(caller, &ask).await?;
        }
        Ok(())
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
        let live = self.read(session.pages.live_page(&page.page)).await?;
        Ok(live.role == Some(PageRole::Owner))
    }
}
