use async_trait::async_trait;
use nessa_auth::application::ports::AccessError;
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_auth::domain::PrincipalId;
use nessa_auth::{application::org_link::LinkRefusal, application::org_link::OrgLink};
use nessa_conversation::application::{ConversationError, ConversationService, LinkOrgError};

use super::{LinkAndShares, LinkDecision, NotLinked, OrgLinkKeeper};

#[async_trait]
impl OrgLinkKeeper for ConversationService {
    async fn current(&self) -> Result<Option<OrgLink>, AccessError> {
        self.org_link().await.map_err(|_| AccessError::Unavailable)
    }

    async fn with_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> Result<Option<LinkAndShares>, AccessError> {
        let held = self.org_link_shares(at_ms, most).await;
        let held = held.map_err(|_| AccessError::Unavailable)?;
        Ok(held.map(|held| LinkAndShares {
            link: held.link,
            shared_with: held.shared_with,
            complete: held.complete,
        }))
    }

    async fn link(
        &self,
        decide: LinkDecision<'_>,
        by: &PrincipalId,
        at_ms: u64,
    ) -> Result<OrgLink, NotLinked> {
        let linked = self.link_org(decide, by, at_ms).await;
        linked.map_err(|error| match error {
            LinkOrgError::Refused(refusal) => refusal,
            LinkOrgError::Store(ConversationError::IdempotencyConflict) => {
                NotLinked::Refused(LinkRefusal::OtherOrganization)
            }
            LinkOrgError::Store(ConversationError::OrgLinkStale) => {
                NotLinked::Refused(LinkRefusal::Statement(StatementRefusal::Older))
            }
            LinkOrgError::Store(_) => NotLinked::OutcomeUnknown,
        })
    }

    async fn unlink(&self, by: &PrincipalId, at_ms: u64) -> Result<usize, AccessError> {
        let removed = self.unlink_org(by, at_ms).await;
        removed.map_err(|_| AccessError::Unavailable)
    }
}
