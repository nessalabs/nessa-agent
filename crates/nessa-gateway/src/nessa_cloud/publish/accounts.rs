use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::Pass;
use nessa_builders::{application::Pages as BuildersPages, infrastructure::WirePages};
use nessa_publish::{
    application::{Account, AccountProblem, Accounts, Session},
    infrastructure::HttpPages,
};
use url::Url;

use crate::nessa_cloud::{
    application::{CloudError, HeldConnections},
    builders::{BuildersGate, OneSignIn},
    domain::CloudTier,
    infrastructure::{service_client, SERVICE_ANSWERS_WITHIN},
};

pub struct SignedInAccounts {
    connections: HeldConnections,
    http: reqwest::Client,
    pages_url: Url,
}

impl SignedInAccounts {
    pub fn new(connections: HeldConnections, pages_url: Url) -> reqwest::Result<Self> {
        Ok(Self {
            connections,
            http: service_client("Nessa-Pages", SERVICE_ANSWERS_WITHIN)?,
            pages_url,
        })
    }

    async fn service(&self) -> Result<(HttpPages, Account, Pass), AccountProblem> {
        let held = self.connections.holds().await;
        let held = held
            .map_err(|problem| match problem {
                CloudError::VaultLocked => AccountProblem::Locked,
                _ => AccountProblem::Unavailable,
            })?
            .ok_or(AccountProblem::NotConnected)?;
        let person = held.connection.account();
        let account = Account {
            id: person.user_id().to_owned(),
            username: person.username().map(str::to_owned),
            badge: person.tier() == CloudTier::Free,
        };
        let pass = held.holding.pass().clone();
        let pages = HttpPages::new(self.http.clone(), self.pages_url.clone(), pass.clone());
        Ok((pages, account, pass))
    }
}

pub struct PublishingAccounts {
    accounts: Arc<SignedInAccounts>,
    builders: Arc<BuildersGate>,
}

pub struct Opened {
    pub pages: Arc<dyn BuildersPages>,
    pub session: Result<Session, AccountProblem>,
    pub pass: Option<Pass>,
}

impl PublishingAccounts {
    pub fn new(accounts: Arc<SignedInAccounts>, builders: Arc<BuildersGate>) -> Self {
        Self { accounts, builders }
    }

    pub async fn open(&self) -> Opened {
        let signed_in = self.accounts.service().await;
        let wire = OneSignIn::of(
            signed_in
                .as_ref()
                .map(|(pages, account, _)| (pages.clone(), account.id.clone()))
                .map_err(|problem| *problem),
        );
        let pages: Arc<dyn BuildersPages> = Arc::new(WirePages::new(Arc::new(wire)));
        let pass = signed_in.as_ref().ok().map(|(_, _, pass)| pass.clone());
        let session = signed_in.map(|(service, account, _)| Session {
            builders: self.builders.asking(pages.clone()),
            pages: Arc::new(service),
            account,
        });
        Opened {
            pages,
            session,
            pass,
        }
    }
}

#[async_trait]
impl Accounts for PublishingAccounts {
    async fn session(&self) -> Result<Session, AccountProblem> {
        self.open().await.session
    }
}
