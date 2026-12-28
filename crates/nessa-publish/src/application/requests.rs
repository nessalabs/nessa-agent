use super::{Pages, Session};
use crate::domain::{Asked, PageProblem, RequestRecord};

impl RequestRecord {
    pub(super) fn new(session: &Session, input: String) -> Self {
        Self {
            account: session.account.id.clone(),
            input,
            state: Asked::New,
            version: None,
            live_before: None,
            moved: None,
            again: false,
        }
    }

    fn is_for(&self, other: &Self) -> bool {
        self.account == other.account && self.input == other.input
    }
}

impl Pages {
    pub(super) async fn held(
        &self,
        request: &str,
        fresh: &RequestRecord,
    ) -> Result<Option<RequestRecord>, PageProblem> {
        match self.world.ledger.request(request).await? {
            Some(held) if !held.is_for(fresh) => Err(PageProblem::RequestConflict),
            held => Ok(held),
        }
    }

    pub(super) async fn claim(
        &self,
        request: &str,
        fresh: RequestRecord,
    ) -> Result<RequestRecord, PageProblem> {
        if let Some(held) = self.held(request, &fresh).await? {
            return Ok(held);
        }
        if self.world.ledger.claim(request, &fresh).await? {
            Ok(fresh)
        } else {
            Err(PageProblem::RequestConflict)
        }
    }
}
