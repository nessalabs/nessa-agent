use std::sync::Arc;

use async_trait::async_trait;
use nessa_builders::{
    application::{Caller, MadeRelease, ReleaseMaker},
    domain::{BuildersProblem, PagesProblem},
};
use nessa_publish::{
    application::{Caller as PagesCaller, Pages, ReleaseAsk},
    domain::PageProblem,
};

pub struct PublishedReleases {
    pages: Arc<Pages>,
}

impl PublishedReleases {
    pub fn new(pages: Arc<Pages>) -> Self {
        Self { pages }
    }
}

pub(crate) fn person(caller: &Caller) -> PagesCaller {
    PagesCaller {
        organization: caller.organization_id.clone(),
        principal: caller.principal_id.clone(),
        credential: caller.credential_id.clone(),
        agent: None,
    }
}

pub(crate) fn not_done(problem: PageProblem) -> BuildersProblem {
    match problem {
        PageProblem::Locked => BuildersProblem::VaultLocked,
        PageProblem::NotConnected => PagesProblem::NotConnected.into(),
        PageProblem::Unavailable | PageProblem::UsernameNeeded => PagesProblem::Unavailable.into(),
        PageProblem::Unconfirmed => PagesProblem::Unconfirmed.into(),
        PageProblem::AccountKeyMissing => BuildersProblem::KeyMissing,
        PageProblem::ArtifactNotFound => BuildersProblem::ArtifactNotFound,
        PageProblem::NotPublishable => BuildersProblem::NotPublishable,
        PageProblem::TooLarge => BuildersProblem::TooLarge,
        PageProblem::PageNotFound => BuildersProblem::PageNotFound,
        PageProblem::ReleaseNotFound => BuildersProblem::ReleaseNotFound,
        PageProblem::LimitReached(limit) => PagesProblem::LimitReached(limit).into(),
        PageProblem::Paused { for_everyone } => PagesProblem::Paused { for_everyone }.into(),
        PageProblem::Stopped => PagesProblem::PageStopped.into(),
        PageProblem::NotAllowed => PagesProblem::Forbidden.into(),
        PageProblem::RequestConflict => BuildersProblem::RequestReused,
        PageProblem::Stale(_)
        | PageProblem::AlreadyPublished(_)
        | PageProblem::AccessChanged
        | PageProblem::NotLive => PagesProblem::Changed.into(),
        PageProblem::InvalidRequest
        | PageProblem::TurnEnded
        | PageProblem::AddressTaken
        | PageProblem::SharedContentStays => PagesProblem::Refused.into(),
        PageProblem::StorageUnavailable => BuildersProblem::StorageUnavailable,
        PageProblem::AuditUnavailable => BuildersProblem::AuditUnavailable,
    }
}

#[async_trait]
impl ReleaseMaker for PublishedReleases {
    async fn make_release(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        version: u32,
    ) -> Result<MadeRelease, BuildersProblem> {
        let ask = ReleaseAsk {
            request: request.to_owned(),
            page: page.to_owned(),
            artifact: artifact.to_owned(),
            version,
            note: None,
        };
        let release = self
            .pages
            .make_release(&person(caller), &ask)
            .await
            .map_err(not_done)?;
        Ok(MadeRelease { release })
    }
}
