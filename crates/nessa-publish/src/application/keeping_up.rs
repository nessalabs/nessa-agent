use nessa_cloud_contract::{PageRole, PageStanding};

use super::{Caller, Follows, Pages, Publish, Session, Want};
use crate::domain::{request_id, PageProblem, PageRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptUp {
    Published,
    Already,
    NotFollowing,
}

impl Pages {
    pub fn follows(&self, page: &str) -> Option<Follows> {
        self.world.shared.follows(page)
    }

    pub async fn keep_up(
        &self,
        caller: &Caller,
        record: &PageRecord,
        newest: u32,
    ) -> Result<KeptUp, PageProblem> {
        let is_carried = matches!(
            self.follows(&record.page),
            Some(Follows::Following | Follows::Waiting)
        );
        if record.role != PageRole::Owner || !is_carried {
            return Ok(KeptUp::NotFollowing);
        }
        let session = self.session().await?;
        let page = self.read_page(&session, &record.page).await?;
        if !matches!(page.standing, PageStanding::Live { .. }) || page.stopped_by_nessa {
            return Ok(KeptUp::NotFollowing);
        }
        if self.was_live(&session, record, newest).await? {
            return Ok(KeptUp::Already);
        }
        let step = format!("{}:{newest}:{}", record.page, page.revision);
        let publish = Publish {
            request: request_id("keep-up", &step),
            artifact: record.artifact.clone(),
            version: newest,
            note: None,
            want: Want::Again {
                page: record.page.clone(),
                change: page.revision,
            },
            shown: None,
        };
        self.publish(caller, &publish).await?;
        Ok(KeptUp::Published)
    }

    async fn was_live(
        &self,
        session: &Session,
        record: &PageRecord,
        newest: u32,
    ) -> Result<bool, PageProblem> {
        let notes = self
            .world
            .ledger
            .releases(&session.account.id, &record.page)
            .await?;
        for note in notes {
            if note.artifact != record.artifact || note.version < newest {
                continue;
            }
            let found = self
                .find_release(session, &record.page, &note.release)
                .await?;
            if found.is_some_and(|release| release.last_live_at_ms.is_some()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
