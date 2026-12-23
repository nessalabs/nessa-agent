use nessa_cloud_contract::PageStanding;

use super::{
    service::person_of, sightings::Sight, Caller, PageList, PageView, Pages, ReleaseList,
    ReleaseView, Session, VisitDay,
};
use crate::domain::{PageProblem, PageSlot};

impl Pages {
    pub async fn list(
        &self,
        caller: &Caller,
        after: Option<&str>,
    ) -> Result<PageList, PageProblem> {
        let session = self.session().await?;
        let (seen, listed) = self
            .sighted(
                &session,
                || self.read(|| session.pages.list_pages(after)),
                |listed| {
                    let pages = listed.items.iter();
                    pages
                        .map(|page| Sight {
                            page: page.clone(),
                            live: None,
                        })
                        .collect()
                },
            )
            .await?;
        let mut pages = Vec::with_capacity(listed.items.len());
        for page in listed.items {
            pages.push(self.view(caller, &session, page, None, seen).await?);
        }
        Ok(PageList {
            pages,
            next: listed.next,
        })
    }

    pub async fn page(&self, caller: &Caller, page: &str) -> Result<PageView, PageProblem> {
        let session = self.session().await?;
        self.look(caller, &session, page).await
    }

    pub async fn find(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<PageView>, PageProblem> {
        let session = self.session().await?;
        self.find_in(&session, caller, artifact).await
    }

    pub(super) async fn find_in(
        &self,
        session: &Session,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<PageView>, PageProblem> {
        let account = &session.account.id;
        let PageSlot::Page(record) = self.world.ledger.slot(account, artifact).await? else {
            return Ok(None);
        };
        match self.look(caller, session, &record.page).await {
            Ok(view) => Ok(Some(view)),
            Err(PageProblem::PageNotFound) => Ok(None),
            Err(problem) => Err(problem),
        }
    }

    pub async fn releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseList, PageProblem> {
        let session = self.session().await?;
        let now = self.read_page(&session, page).await?;
        let listed = self
            .read(|| session.pages.list_releases(page, after))
            .await?;
        let notes = self
            .world
            .ledger
            .releases(&session.account.id, page)
            .await?;
        let everyone = self.world.builders.everyone(page).await;
        let releases = listed
            .items
            .into_iter()
            .map(|release| {
                let note = notes.iter().find(|note| note.release == release.release);
                ReleaseView {
                    live: matches!(
                        &now.standing,
                        PageStanding::Live { release: live, .. } if *live == release.release
                    ),
                    artifact_version: note.map(|note| note.version),
                    note: note.and_then(|note| note.note.clone()),
                    by: person_of(&everyone, &release.created_by)
                        .and_then(|person| person.name.clone()),
                    at_ms: release.created_at_ms,
                    last_live_at_ms: release.last_live_at_ms,
                    release: release.release,
                }
            })
            .collect();
        Ok(ReleaseList {
            releases,
            next: listed.next,
        })
    }

    pub async fn visits(&self, page: &str) -> Result<Vec<VisitDay>, PageProblem> {
        let session = self.session().await?;
        let visits = self.read(|| session.pages.visits(page)).await?;
        Ok(visits
            .days
            .into_iter()
            .rev()
            .map(|day| VisitDay {
                start_ms: day.start_ms,
                opens: day.opens,
            })
            .collect())
    }
}
