use nessa_cloud_contract::{Page, Refusal, ReleaseSummary, SwitchPageRequest};
use nessa_publish_core::{moved, Request, Verdict};

use super::{Pages, Session};
use crate::domain::{request_id, PageProblem, RequestRecord, SwitchCall};

const MOST_RELEASE_PAGES: usize = 20;

impl Pages {
    pub(super) async fn find_release(
        &self,
        session: &Session,
        page: &str,
        release: &str,
    ) -> Result<Option<ReleaseSummary>, PageProblem> {
        let mut after: Option<String> = None;
        for _ in 0..MOST_RELEASE_PAGES {
            let listed = self
                .read(|| session.pages.list_releases(page, after.as_deref()))
                .await?;
            if let Some(found) = listed
                .items
                .into_iter()
                .find(|found| found.release == release)
            {
                return Ok(Some(found));
            }
            match listed.next {
                Some(next) => after = Some(next),
                None => return Ok(None),
            }
        }
        Err(PageProblem::Unavailable)
    }

    pub(super) async fn save_switch(
        &self,
        request: &str,
        record: &RequestRecord,
        switch: &SwitchCall,
    ) -> Result<RequestRecord, PageProblem> {
        let record = RequestRecord {
            state: Request::Switching(switch.clone()),
            ..record.clone()
        };
        self.world.ledger.save_request(request, &record).await?;
        Ok(record)
    }

    pub(super) async fn send_switch(
        &self,
        session: &Session,
        request: &str,
        record: &RequestRecord,
        switch: &SwitchCall,
        sent_before: bool,
    ) -> Result<Page, PageProblem> {
        let ledger = &self.world.ledger;
        let call = SwitchPageRequest {
            request_id: request_id(request, "switch"),
            revision: switch.revision,
            release: switch.release.clone(),
            from_draft: switch.from_draft,
        };
        let sent = self
            .answered(sent_before, || {
                session.pages.switch_page(&switch.page, &call)
            })
            .await?;
        let published = RequestRecord {
            state: Request::Published(switch.clone()),
            ..record.clone()
        };
        let refused = match sent {
            Ok(page) => {
                ledger
                    .save_request(request, &published)
                    .await
                    .map_err(|_| PageProblem::Unconfirmed)?;
                return Ok(page);
            }
            Err(refused) => refused,
        };
        let maybe_sent = refused.maybe_done;
        if !matches!(
            *refused.refusal,
            Refusal::Changed { .. } | Refusal::DraftChanged { .. } | Refusal::ReleaseGone { .. }
        ) {
            if maybe_sent {
                return Err(PageProblem::Unconfirmed);
            }
            let fresh = RequestRecord {
                state: Request::New,
                ..record.clone()
            };
            ledger.save_request(request, &fresh).await?;
            return Err(refused.unseen());
        }
        let unconfirmed = |_| PageProblem::Unconfirmed;
        let went_live = maybe_sent
            && match self
                .find_release(session, &switch.page, &switch.release)
                .await
                .map_err(unconfirmed)?
            {
                Some(found) => found.last_live_at_ms > record.live_before,
                None => {
                    let now = self
                        .read_page(session, &switch.page)
                        .await
                        .map_err(unconfirmed)?;
                    if now.revision != switch.revision {
                        return Err(PageProblem::Unconfirmed);
                    }
                    false
                }
            };
        match moved(went_live) {
            Verdict::Published => {
                ledger
                    .save_request(request, &published)
                    .await
                    .map_err(|_| PageProblem::Unconfirmed)?;
                self.read_page(session, &switch.page)
                    .await
                    .map_err(|_| PageProblem::Unconfirmed)
            }
            Verdict::Refused => {
                let refused = RequestRecord {
                    state: Request::Refused,
                    ..record.clone()
                };
                ledger.save_request(request, &refused).await?;
                Err(PageProblem::Stale(
                    self.elsewhere(session, &switch.page).await?,
                ))
            }
        }
    }
}
