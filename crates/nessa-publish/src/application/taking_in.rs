use nessa_cloud_contract::{PageReach, PageRole};

use super::{service::Acting, After, Caller, PageAct, Pages, Session};
use crate::domain::{digest, PageProblem, PageRecord, PageSlot, RequestRecord};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeIn {
    pub request: String,
    pub page: String,
    pub artifact: String,
    pub instead_of: Option<String>,
    pub access: PageReach,
}

fn seen_as(access: PageReach, now: PageReach) -> PageReach {
    if access == now {
        now
    } else {
        PageReach::Private
    }
}

impl Pages {
    pub async fn kept(&self, page: &str) -> Result<Option<PageRecord>, PageProblem> {
        let session = self.session().await?;
        Ok(self.world.ledger.page(&session.account.id, page).await?)
    }

    pub async fn artifact_of(&self, page: &str) -> Result<Option<String>, PageProblem> {
        Ok(self.kept(page).await?.map(|record| record.artifact))
    }

    pub async fn is_another_page(&self, page: &str, artifact: &str) -> Result<bool, PageProblem> {
        let session = self.session().await?;
        let slot = self
            .world
            .ledger
            .slot(&session.account.id, artifact)
            .await?;
        Ok(match slot {
            PageSlot::Empty => false,
            PageSlot::Making(_) => true,
            PageSlot::Page(record) => record.page != page,
        })
    }

    pub async fn take_in(&self, caller: &Caller, take: &TakeIn) -> Result<String, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &take.page).await?;
        let act = PageAct::TakeIn {
            artifact: take.artifact.clone(),
            access: take.access,
        };
        let acting = self
            .asked(Acting {
                caller,
                session: &session,
                operation: &take.request,
                page: Some(&take.page),
                decided_on: None,
                found: None,
                act: &act,
                again: false,
            })
            .await?;
        let ended = self.take_in_turn(caller, &session, take, record).await;
        self.ended(&acting, ended, |_| After::default()).await
    }

    async fn take_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        take: &TakeIn,
        record: Option<PageRecord>,
    ) -> Result<String, PageProblem> {
        let ledger = &self.world.ledger;
        let account = &session.account.id;
        let input = serde_json::json!(["takeIn", take.page, take.access]).to_string();
        let fresh = RequestRecord::new(session, digest(input.as_bytes()));
        let is_first = self.held(&take.request, &fresh).await?.is_none();
        let role = self
            .read(session.pages.live_page(&take.page))
            .await?
            .role
            .unwrap_or(PageRole::View);
        let page = self.read_page(session, &take.page).await?;
        let reach = seen_as(take.access, page.reach);
        let kept = match record {
            Some(record) if take.instead_of.as_ref() == Some(&record.artifact) => {
                self.is_free(session, take).await?;
                ledger
                    .give_page_to(account, &take.page, &take.artifact)
                    .await?;
                Some(PageRecord {
                    artifact: take.artifact.clone(),
                    ..record
                })
            }
            record => record,
        };
        let decided = match kept {
            None => {
                self.is_free(session, take).await?;
                PageRecord {
                    page: take.page.clone(),
                    artifact: take.artifact.clone(),
                    owner: caller.principal.clone(),
                    kind: page.kind,
                    reach,
                    name: None,
                    was_public: reach == PageReach::Public,
                    moving: None,
                    chosen_by: take.request.clone(),
                    role,
                }
            }
            Some(record)
                if record.role != PageRole::Owner
                    && (is_first || record.chosen_by == take.request) =>
            {
                PageRecord {
                    reach,
                    was_public: record.was_public || reach == PageReach::Public,
                    chosen_by: take.request.clone(),
                    role,
                    ..record
                }
            }
            Some(record) => return Ok(record.artifact),
        };
        ledger.save_page(account, &decided).await?;
        self.claim(&take.request, fresh).await?;
        Ok(decided.artifact)
    }

    async fn is_free(&self, session: &Session, take: &TakeIn) -> Result<(), PageProblem> {
        match self
            .world
            .ledger
            .slot(&session.account.id, &take.artifact)
            .await?
        {
            PageSlot::Empty => Ok(()),
            _ => Err(PageProblem::InvalidRequest),
        }
    }
}
