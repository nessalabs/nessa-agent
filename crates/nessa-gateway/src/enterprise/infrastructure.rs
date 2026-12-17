use super::application::{AuthorityFeed, Delivered, FeedAnswer};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{pairing::DeviceKey, OrganizationId};
use nessa_enterprise::application::{EnterpriseFeed, ViewAnswer};
use nessa_enterprise::domain::HeldMark;
use std::sync::Arc;

pub struct InProcessFeed {
    authority: Arc<dyn EnterpriseFeed>,
    signer: DeviceKey,
    clock: Arc<dyn Clock>,
}

impl InProcessFeed {
    pub fn new(
        authority: Arc<dyn EnterpriseFeed>,
        signer: DeviceKey,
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
            ViewAnswer::View(view) => FeedAnswer::View(Box::new(Delivered {
                view: *view,
                signed_by: self.signer,
            })),
            ViewAnswer::NotModified => FeedAnswer::NotModified,
            ViewAnswer::NotHeld => FeedAnswer::NotHeld,
            ViewAnswer::Unavailable => FeedAnswer::Unreachable,
        }
    }
}
