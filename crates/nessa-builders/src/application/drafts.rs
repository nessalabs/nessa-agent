use nessa_builders_core::built_over;
use nessa_cloud_contract::{CloseDraftRequest, Page, SetDraftRequest};

use super::service::{Done, PageBuilders};
use super::standing::{has, of_page};
use super::{Action, Caller, Source};
use crate::domain::{request_id_for, BuildersProblem, PagesProblem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftAsk {
    pub page: String,
    pub artifact: String,
    pub version: u32,
    pub replaces: Option<String>,
}

fn draft_of(page: &Page) -> Option<&str> {
    page.draft.as_ref().map(|draft| draft.release.as_str())
}

impl PageBuilders {
    pub async fn publish_draft(
        &self,
        caller: &Caller,
        request: &str,
        ask: &DraftAsk,
    ) -> Result<Page, BuildersProblem> {
        let action = Action::SetDraft {
            page: ask.page.clone(),
            artifact: ask.artifact.clone(),
            version: ask.version,
            replaces: ask.replaces.clone(),
        };
        self.audited(caller, request, action, async {
            let (page, release) = self.set_draft(caller, request, ask).await?;
            Ok(Done::with(page, release))
        })
        .await
    }

    async fn set_draft(
        &self,
        caller: &Caller,
        request: &str,
        ask: &DraftAsk,
    ) -> Result<(Page, String), BuildersProblem> {
        let page = self.parts.pages.page(&ask.page).await.map_err(of_page)?;
        let versions = self.up_to(caller, &ask.artifact, ask.version).await?;
        let digest = versions
            .first()
            .map(|version| version.digest.clone())
            .ok_or(BuildersProblem::ArtifactNotFound)?;
        let records = self.parts.records.of(&ask.page).await?;
        let seen = draft_of(&page) == ask.replaces.as_deref();
        let maybe_mine = page.draft.as_ref().is_some_and(|draft| {
            records
                .iter()
                .any(|record| record.release == draft.release && record.digest == digest)
        });
        if !seen && !maybe_mine {
            return Err(BuildersProblem::AnotherDraft);
        }
        let live = self.live_release(&page).await?;
        let has_live = has(&versions, &records, live.as_deref());
        let made = self
            .parts
            .maker
            .make_release(caller, request, &ask.page, &ask.artifact, ask.version)
            .await?;
        self.made(
            &ask.page,
            &made.release,
            &digest,
            Source {
                artifact: ask.artifact.clone(),
                version: ask.version,
                note: None,
            },
        )
        .await?;
        let asked = SetDraftRequest {
            request_id: request_id_for("set_draft", &ask.page, request),
            release: made.release.clone(),
            replaces: ask.replaces.clone(),
            over: built_over(live, has_live),
        };
        let page = match self.parts.pages.set_draft(&ask.page, &asked).await {
            Ok(page) => page,
            Err(PagesProblem::DraftChanged { current })
                if current
                    .as_ref()
                    .is_some_and(|draft| draft.release == made.release) =>
            {
                self.parts.pages.page(&ask.page).await.map_err(of_page)?
            }
            Err(PagesProblem::DraftChanged { .. }) => return Err(BuildersProblem::AnotherDraft),
            Err(problem) => return Err(of_page(problem)),
        };
        Ok((page, made.release))
    }

    pub async fn close_draft(
        &self,
        caller: &Caller,
        request: &str,
        page_id: &str,
        release: &str,
    ) -> Result<Page, BuildersProblem> {
        let action = Action::CloseDraft {
            page: page_id.to_owned(),
            release: release.to_owned(),
        };
        self.audited(caller, request, action, async {
            let asked = CloseDraftRequest {
                request_id: request_id_for("close_draft", page_id, request),
                release: release.to_owned(),
            };
            let page = self
                .parts
                .pages
                .close_draft(page_id, &asked)
                .await
                .map_err(of_page)?;
            if draft_of(&page).is_some() {
                return Err(BuildersProblem::DraftNotFound);
            }
            Ok(Done::with(page, release))
        })
        .await
    }
}
