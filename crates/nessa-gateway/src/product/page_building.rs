use std::sync::Arc;

use async_trait::async_trait;
use nessa_builders::{
    application::{PageBuilders, PageKeys, SignedInParts},
    infrastructure::UnixMilliseconds,
};
use nessa_publish::application::Pages;

use super::{page_builds::PageViews, publish::PublishedViews};
use crate::{
    conversation::application::ConversationService,
    nessa_cloud::{
        builders::{ArtifactShelf, KeysOfOneSignIn, PublishedReleases},
        publish::PublishingAccounts,
    },
};

pub struct PageBuilderRoutes {
    pub builders: PageBuilders,
    pub views: Arc<dyn PageViews>,
}

#[async_trait]
pub trait PageBuilding: Send + Sync {
    async fn for_one_sign_in(&self) -> PageBuilderRoutes;
}

pub struct SignedInBuilding {
    pub accounts: Arc<PublishingAccounts>,
    pub pages: Arc<Pages>,
    pub builders: Arc<PageBuilders>,
    pub keys: Arc<dyn PageKeys>,
    pub conversations: Arc<ConversationService>,
    pub now: UnixMilliseconds,
}

#[async_trait]
impl PageBuilding for SignedInBuilding {
    async fn for_one_sign_in(&self) -> PageBuilderRoutes {
        let opened = self.accounts.open().await;
        let pages = Arc::new(self.pages.signed_in_as(opened.session));
        let shelf = ArtifactShelf::new(self.conversations.clone(), pages.clone(), self.now.clone());
        let signed_in = SignedInParts {
            pages: opened.pages,
            shelf: Arc::new(shelf),
            maker: Arc::new(PublishedReleases::new(pages.clone())),
            keys: Arc::new(KeysOfOneSignIn::new(self.keys.clone(), opened.pass)),
        };
        PageBuilderRoutes {
            builders: self.builders.signed_in_as(signed_in),
            views: Arc::new(PublishedViews::new(pages)),
        }
    }
}
