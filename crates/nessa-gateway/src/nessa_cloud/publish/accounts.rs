use std::sync::Arc;

use async_trait::async_trait;
use nessa_publish::{
    application::{Account, AccountProblem, Accounts, Session},
    infrastructure::HttpPages,
};
use url::Url;

use crate::nessa_cloud::{
    application::{CloudError, HeldConnections},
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

    pub(in crate::nessa_cloud) async fn service(
        &self,
    ) -> Result<(HttpPages, Account), AccountProblem> {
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
        let pages = HttpPages::new(self.http.clone(), self.pages_url.clone(), pass);
        Ok((pages, account))
    }
}

#[async_trait]
impl Accounts for SignedInAccounts {
    async fn session(&self) -> Result<Session, AccountProblem> {
        let (pages, account) = self.service().await?;
        Ok(Session {
            pages: Arc::new(pages),
            account,
        })
    }
}
