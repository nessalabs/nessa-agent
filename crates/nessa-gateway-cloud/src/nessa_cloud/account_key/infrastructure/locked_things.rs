use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use nessa_account_key::application::{Holding, Initiator, LockedThings};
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
}

#[async_trait]
impl LockedThings for CopiesAndPages {
    async fn remove_all(
        &self,
        holding: &Arc<Holding>,
        by: &Initiator,
    ) -> Result<(), KeyServiceProblem> {
        let Initiator::Person(person) = by else {
            return Err(KeyServiceProblem::Refused);
        };
        let caller = Caller {
            organization: person.organization_id.clone(),
            principal: person.principal_id.clone(),
            credential: person.credential_id.clone(),
            agent: person.agent.clone(),
        };
        let pages = self.pages.get().and_then(Weak::upgrade);
        let pages = pages.ok_or(KeyServiceProblem::Unavailable)?;
        let account = &holding.pass().session().account;
        self.copies.stop_everywhere(account).await?;
        let deleted = pages.delete_every_locked(&caller, account).await;
        deleted.map_err(|problem| problem_of(&problem))
    }
}

fn problem_of(problem: &PageProblem) -> KeyServiceProblem {
    tracing::warn!(
        cause = problem.cause(),
        "starting over: a page could not be deleted"
    );
    match problem {
        PageProblem::NotConnected => KeyServiceProblem::SignInRequired,
        PageProblem::NotAllowed | PageProblem::Stopped => KeyServiceProblem::Refused,
        _ => KeyServiceProblem::Unavailable,
    }
}
