use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use nessa_account_key::application::{Holding, Initiator, LockedThing, LockedThings};
use nessa_account_key::domain::KeyServiceProblem;
use nessa_publish::application::{Caller, Pages};
use nessa_publish::domain::PageProblem;

use crate::nessa_cloud::copies::infrastructure::CloudCopyLocks;

pub struct CopiesAndPages {
    copies: Arc<CloudCopyLocks>,
    pages: OnceLock<Weak<Pages>>,
}

impl CopiesAndPages {
    pub fn new(copies: Arc<CloudCopyLocks>) -> Self {
        Self {
            copies,
            pages: OnceLock::new(),
        }
    }

    pub fn bind(&self, pages: &Arc<Pages>) {
        if self.pages.set(Arc::downgrade(pages)).is_err() {
            tracing::error!("the pages of this computer were already bound; the first stay");
        }
    }

    fn pages(&self) -> Result<Arc<Pages>, KeyServiceProblem> {
        let pages = self.pages.get().and_then(Weak::upgrade);
        pages.ok_or(KeyServiceProblem::Unavailable)
    }
}

#[async_trait]
impl LockedThings for CopiesAndPages {
    async fn left(&self, holding: &Arc<Holding>) -> Result<Vec<LockedThing>, KeyServiceProblem> {
        let account = &holding.pass().session().account;
        let pages = self.pages()?;
        let shelves = self.copies.open_shelves(account).await?;
        let locked = pages.locked_pages_of(account).await;
        let locked = locked.map_err(|problem| problem_of(&problem))?;
        let shelves = shelves.into_iter().map(|shelf| LockedThing::Copies {
            gateway: shelf.gateway,
            run: shelf.run,
        });
        let locked = locked.into_iter().map(|page| LockedThing::Page {
            page: page.page,
            revision: page.revision,
        });
        Ok(shelves.chain(locked).collect())
    }

    async fn remove(
        &self,
        holding: &Arc<Holding>,
        by: &Initiator,
        thing: &LockedThing,
    ) -> Result<(), KeyServiceProblem> {
        let Initiator::Person(person) = by else {
            return Err(KeyServiceProblem::Refused);
        };
        let account = &holding.pass().session().account;
        let (page, revision) = match thing {
            LockedThing::Copies { gateway, run } => {
                return self.copies.stop_shelf(account, gateway, *run).await;
            }
            LockedThing::Page { page, revision } => (page, *revision),
        };
        let caller = Caller {
            organization: person.organization_id.clone(),
            principal: person.principal_id.clone(),
            credential: person.credential_id.clone(),
            agent: person.agent.clone(),
        };
        let pages = self.pages()?;
        let deleted = pages.delete_locked(&caller, account, page, revision).await;
        deleted.map_err(|problem| problem_of(&problem))
    }
}

fn problem_of(problem: &PageProblem) -> KeyServiceProblem {
    tracing::warn!(
        cause = problem.cause(),
        "starting over: a page could not be read or deleted"
    );
    match problem {
        PageProblem::Stale(now) => KeyServiceProblem::Changed {
            current: now.change,
        },
        PageProblem::NotConnected => KeyServiceProblem::SignInRequired,
        PageProblem::NotAllowed | PageProblem::Stopped => KeyServiceProblem::Refused,
        _ => KeyServiceProblem::Unavailable,
    }
}
