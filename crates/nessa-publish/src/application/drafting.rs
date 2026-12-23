use super::{first::Mine, Caller, Pages, Session};
use crate::domain::{PageProblem, ReleaseNote};

use super::publishing::{ready, Ready};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsk {
    pub request: String,
    pub page: String,
    pub artifact: String,
    pub version: u32,
    pub note: Option<String>,
}

impl Pages {
    pub async fn make_release(
        &self,
        caller: &Caller,
        ask: &ReleaseAsk,
    ) -> Result<String, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let record = record
            .filter(|record| record.artifact == ask.artifact)
            .ok_or(PageProblem::PageNotFound)?;
        let version = self
            .world
            .artifacts
            .version(caller, &ask.artifact, ask.version)
            .await?;
        let ready = ready(version)?;
        let page = self.read_page(&session, &ask.page).await?;
        let mine = self.agreed(&session, page, record).await?;
        if mine.record.kind != ready.kind {
            return Err(PageProblem::NotPublishable);
        }
        if mine.page.stopped_by_nessa {
            return Err(PageProblem::Stopped);
        }
        self.send_release(caller, &session, ask, &mine, &ready)
            .await
    }

    pub(super) async fn send_release(
        &self,
        caller: &Caller,
        session: &Session,
        ask: &ReleaseAsk,
        mine: &Mine,
        ready: &Ready,
    ) -> Result<String, PageProblem> {
        let release = self
            .send_files(caller, session, &ask.request, mine, &ready.files)
            .await?;
        let page = &mine.page.page;
        self.world
            .ledger
            .save_release(
                &session.account.id,
                page,
                &ReleaseNote {
                    release: release.clone(),
                    artifact: ask.artifact.clone(),
                    version: ask.version,
                    note: ask.note.clone(),
                },
            )
            .await?;
        self.world
            .builders
            .made(page, &release, &ready.digest)
            .await?;
        Ok(release)
    }
}
