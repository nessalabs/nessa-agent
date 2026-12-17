use super::application::{AuthorityFeed, FeedAnswer};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::application::{EnterpriseFeed, EnterpriseSigner, ViewAnswer};
use nessa_enterprise::domain::HeldMark;
use std::sync::Arc;

pub struct InProcessFeed {
    authority: Arc<dyn EnterpriseFeed>,
    signer: Arc<dyn EnterpriseSigner>,
    clock: Arc<dyn Clock>,
}

impl InProcessFeed {
    pub fn new(
        authority: Arc<dyn EnterpriseFeed>,
        signer: Arc<dyn EnterpriseSigner>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            authority,
            signer,
            clock,
        }
    }
}

#[async_trait]
impl AuthorityFeed for InProcessFeed {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer {
        let now_ms = self.clock.unix_milliseconds();
        match self.authority.view(organization, after, now_ms).await {
            ViewAnswer::View(view) => match self.signer.sign(*view).await {
                Ok(signed) => FeedAnswer::View(Box::new(signed)),
                Err(_) => FeedAnswer::Unreachable,
            },
            ViewAnswer::NotModified => FeedAnswer::NotModified,
            ViewAnswer::NotHeld => FeedAnswer::NotHeld,
            ViewAnswer::Unavailable => FeedAnswer::Unreachable,
        }
    }
}
