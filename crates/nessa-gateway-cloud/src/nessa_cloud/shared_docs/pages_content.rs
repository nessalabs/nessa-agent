use async_trait::async_trait;
use nessa_cloud_contract::{LivePage, PageRecord as Page};
use nessa_publish::{
    application::{Follows, Session, SharedContent},
    domain::{PageProblem, PageRecord},
};
use nessa_shared_docs::{
    application::{Carried, NotKnown, SettleProblem, SharedDocs},
    domain::Rest,
};

use super::{LedgerPages, SharedDocuments};

pub struct PagesContent {
    pub documents: SharedDocuments,
    pub pages: LedgerPages,
}

fn problem(problem: SettleProblem) -> PageProblem {
    match problem {
        SettleProblem::SignedOut => PageProblem::NotConnected,
        SettleProblem::Stopped(rest) => match rest {
            Rest::Stopped => PageProblem::Stopped,
            Rest::Removed | Rest::NotFound => PageProblem::PageNotFound,
            Rest::Paused { for_everyone } => PageProblem::Paused { for_everyone },
            Rest::LimitReached(limit) => PageProblem::LimitReached(limit),
            Rest::NotAllowed => PageProblem::NotAllowed,
            Rest::TooLarge => PageProblem::TooLarge,
            Rest::NotMoved | Rest::Refused => PageProblem::Unavailable,
        },
        SettleProblem::Later | SettleProblem::NotShared => PageProblem::Unavailable,
    }
}

pub(super) const fn follows(carried: Carried) -> Follows {
    match carried {
        Carried::InStep | Carried::Behind => Follows::Following,
        Carried::Away => Follows::Waiting,
        Carried::SignedOut | Carried::Resting(_) => Follows::Stopped,
    }
}

pub(super) async fn ready(pages: &LedgerPages, record: &PageRecord) -> Result<(), PageProblem> {
    let shared = pages.content(record).await;
    let shared = shared.map_err(|NotKnown| PageProblem::StorageUnavailable)?;
    shared.map(drop).ok_or(PageProblem::ArtifactNotFound)
}

pub(super) async fn settle(
    docs: &SharedDocs,
    pages: &LedgerPages,
    record: &PageRecord,
) -> Result<(), PageProblem> {
    let shared = pages.content(record).await;
    let shared = shared
        .map_err(|NotKnown| PageProblem::StorageUnavailable)?
        .ok_or(PageProblem::ArtifactNotFound)?;
    docs.settle(shared).await.map_err(problem)
}

#[async_trait]
impl SharedContent for PagesContent {
    fn stays(&self, _page: &Page, _live: &LivePage) -> bool {
        false
    }

    fn follows(&self, page: &str) -> Option<Follows> {
        self.documents.docs.doc_status(page).map(follows)
    }

    async fn ready(&self, record: &PageRecord) -> Result<(), PageProblem> {
        ready(&self.pages, record).await
    }

    async fn settle(&self, _session: &Session, record: &PageRecord) -> Result<(), PageProblem> {
        settle(&self.documents.docs, &self.pages, record).await
    }

    fn live_changed(&self, page: &str) {
        self.documents.docs.look_again(Some(page));
    }
}
