use nessa_cloud_contract::{RestoreSaveRequest, Save, SavePage};

use super::service::{Done, PageBuilders};
use super::standing::of_page;
use super::{Action, Caller};
use crate::domain::{request_id_for, BuildersProblem, PagesProblem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutBack {
    pub replaced: Option<Save>,
}

impl PageBuilders {
    pub async fn saves(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<SavePage, BuildersProblem> {
        let live = self.parts.pages.live_page(page).await.map_err(of_page)?;
        self.parts
            .pages
            .saves(&live.room, after)
            .await
            .map_err(of_page)
    }

    pub async fn restore_save(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        save: &str,
        change: u64,
    ) -> Result<PutBack, BuildersProblem> {
        let action = Action::RestoreSave {
            page: page.to_owned(),
            save: save.to_owned(),
            change,
        };
        self.audited(caller, request, action, async {
            self.parts.shelf.may_open_up(caller, page).await?;
            let live = self.parts.pages.live_page(page).await.map_err(of_page)?;
            let asked = RestoreSaveRequest {
                request_id: request_id_for("restore_save", page, request),
                revision: change,
            };
            let replaced = self
                .parts
                .pages
                .restore_save(&live.room, save, &asked)
                .await
                .map_err(|problem| match problem {
                    PagesProblem::NotFound => BuildersProblem::SaveNotFound,
                    other => BuildersProblem::Pages(other),
                })?
                .replaced;
            let kept = replaced.as_ref().map(|save| save.save.clone());
            Ok(Done {
                answer: PutBack { replaced },
                result: kept,
                taken: None,
                left: None,
            })
        })
        .await
    }
}
