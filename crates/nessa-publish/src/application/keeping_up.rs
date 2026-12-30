use nessa_cloud_contract::{PageRole, PageStanding};
use nessa_publish_core::follow::{is_wanted, Live};

use super::{Caller, Follows, Pages, Publish, Session, Want};
use crate::domain::{request_id, Page, PageProblem, PageRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptUp {
    Published,
    Already,
    NotFollowing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Newest {
    pub version: u32,
    pub saved_at_ms: u64,
}

impl Pages {
    pub fn follows(&self, page: &str) -> Option<Follows> {
        self.world.shared.follows(page)
    }

    pub fn is_carried(&self, page: &str) -> bool {
        matches!(
            self.follows(page),
            Some(Follows::Following | Follows::Waiting)
        )
    }

    pub async fn keep_up(
        &self,
        caller: &Caller,
        record: &PageRecord,
        newest: Newest,
    ) -> Result<KeptUp, PageProblem> {
        if record.role != PageRole::Owner || !self.is_carried(&record.page) {
            return Ok(KeptUp::NotFollowing);
        }
        let session = self.session().await?;
        let page = self.read_page(&session, &record.page).await?;
        let Some(live) = self.live_now(&session, record, &page).await? else {
            return Ok(KeptUp::NotFollowing);
        };
        if !is_wanted(newest.version, newest.saved_at_ms, live) {
            return Ok(KeptUp::Already);
        }
        if !self.is_shown_live(&session, &record.page).await? {
            return Ok(KeptUp::NotFollowing);
        }
        let step = format!("{}:{}:{}", record.page, newest.version, page.revision);
        let publish = Publish {
            request: request_id("keep-up", &step),
            artifact: record.artifact.clone(),
            version: newest.version,
            note: None,
            want: Want::Follow {
                page: record.page.clone(),
                change: page.revision,
            },
            shown: None,
        };
        self.publish(caller, &publish).await?;
        Ok(KeptUp::Published)
    }

    pub(super) async fn still_follows(
        &self,
        session: &Session,
        publish: &Publish,
        page: &str,
    ) -> Result<(), PageProblem> {
        if !matches!(publish.want, Want::Follow { .. }) || self.is_shown_live(session, page).await?
        {
            return Ok(());
        }
        Err(PageProblem::Stale(self.elsewhere(session, page).await?))
    }

    async fn is_shown_live(&self, session: &Session, page: &str) -> Result<bool, PageProblem> {
        let live = self.read(session.pages.live_page(page)).await?;
        Ok(live.together)
    }

    async fn live_now(
        &self,
        session: &Session,
        record: &PageRecord,
        page: &Page,
    ) -> Result<Option<Live>, PageProblem> {
        let PageStanding::Live { release, since_ms } = &page.standing else {
            return Ok(None);
        };
        if page.stopped_by_nessa {
            return Ok(None);
        }
        let ledger = &self.world.ledger;
        let mut notes = ledger.releases(&session.account.id, &record.page).await?;
        notes.retain(|note| note.artifact == record.artifact);
        let version = notes
            .iter()
            .find(|note| note.release == *release)
            .map(|note| note.version);
        let mut went_back = version.is_none();
        for note in notes.iter().filter(|note| Some(note.version) > version) {
            if went_back {
                break;
            }
            let found = self.find_release(session, &record.page, &note.release);
            went_back = found
                .await?
                .is_none_or(|release| release.last_live_at_ms.is_some());
        }
        Ok(Some(Live {
            version,
            since_ms: *since_ms,
            went_back,
        }))
    }
}
