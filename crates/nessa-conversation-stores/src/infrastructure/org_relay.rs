use crate::application::{
    ConversationError, ConversationFuture, HeldOrgLink, OrgLinkShares, OrgLinkStore,
};
use nessa_auth_ports::application::org_link::OrgLink;
use nessa_auth_ports::domain::PrincipalId;
use nessa_auth_ports::{
    application::org_relay::OrgRelayCredential, application::org_relay::OrgRelayServe,
};
use std::sync::Arc;
use tokio::sync::watch;

pub struct OrgRelayWatch {
    serve: watch::Sender<Option<OrgRelayServe>>,
}

impl OrgRelayWatch {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            serve: watch::channel(None).0,
        })
    }

    fn publish(&self, link: Option<&OrgLink>) {
        let next = link.and_then(|link| {
            link.relay().map(|relay| OrgRelayServe {
                relay: relay.to_owned(),
                registration: link.registration().to_owned(),
            })
        });
        self.serve.send_if_modified(|current| {
            let changed = *current != next;
            *current = next;
            changed
        });
    }
}

impl OrgRelayCredential for OrgRelayWatch {
    fn watch(&self) -> watch::Receiver<Option<OrgRelayServe>> {
        self.serve.subscribe()
    }
}

pub struct PublishedOrgLinks {
    links: Arc<dyn OrgLinkStore>,
    relay: Arc<OrgRelayWatch>,
}

impl PublishedOrgLinks {
    pub async fn open(
        links: Arc<dyn OrgLinkStore>,
        relay: Arc<OrgRelayWatch>,
    ) -> Result<Self, ConversationError> {
        let published = Self { links, relay };
        let link = published.links.org_link().await?;
        published.relay.publish(link.as_ref());
        Ok(published)
    }

    async fn republish(&self) {
        match self.links.org_link().await {
            Ok(link) => self.relay.publish(link.as_ref()),
            Err(error) => {
                tracing::warn!(%error, "organization link unreadable; organization relay stopped");
                self.relay.publish(None);
            }
        }
    }
}

impl OrgLinkStore for PublishedOrgLinks {
    fn held_org_link(&self) -> ConversationFuture<'_, Option<HeldOrgLink>> {
        self.links.held_org_link()
    }

    fn org_link_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> ConversationFuture<'_, Option<OrgLinkShares>> {
        self.links.org_link_shares(at_ms, most)
    }

    fn link_org<'a>(
        &'a self,
        link: OrgLink,
        by: &'a PrincipalId,
        at_ms: u64,
    ) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            let linked = self.links.link_org(link, by, at_ms).await;
            self.republish().await;
            linked
        })
    }

    fn unlink_org<'a>(&'a self, by: &'a PrincipalId, at_ms: u64) -> ConversationFuture<'a, usize> {
        Box::pin(async move {
            let unlinked = self.links.unlink_org(by, at_ms).await;
            self.republish().await;
            unlinked
        })
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/unit/org_relay_tests.rs"]
mod tests;
