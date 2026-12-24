use std::sync::Arc;

use async_trait::async_trait;
use nessa_builders::{
    application::{Caller, PageBuilders, PageKeys, SignedInParts},
    domain::BuildersProblem,
    infrastructure::UnixMilliseconds,
};
use nessa_publish::application::Pages;

use nessa_contract_cloud::shapes::Page;
use nessa_conversation::application::ConversationService;

use super::shown::page;
use crate::nessa_cloud::{
    builders::{not_done, person, ArtifactShelf, KeysOfOneSignIn, PublishedReleases},
    publish::PublishingAccounts,
};

#[async_trait]
pub trait PageViews: Send + Sync {
    async fn view(&self, caller: &Caller, page: &str) -> Result<Page, BuildersProblem>;
}

pub struct PublishedViews {
    pages: Arc<Pages>,
}

impl PublishedViews {
    pub fn new(pages: Arc<Pages>) -> Self {
        Self { pages }
    }
}

#[async_trait]
impl PageViews for PublishedViews {
    async fn view(&self, caller: &Caller, wanted: &str) -> Result<Page, BuildersProblem> {
        let seen = self.pages.page(&person(caller), wanted).await;
        seen.and_then(|view| page(&view)).map_err(not_done)
    }
}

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
