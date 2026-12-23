use std::sync::Arc;

use async_trait::async_trait;
use nessa_publish::{
    application::{Account, AccountProblem, Accounts, Session},
    infrastructure::HttpPages,
};
use url::Url;
use zeroize::Zeroizing;

use crate::nessa_cloud::{
    application::{CloudError, NessaCloudConnections},
    domain::CloudTier,
    infrastructure::{service_client, SERVICE_ANSWERS_WITHIN},
};

pub struct SignedInAccounts {
    connections: Arc<NessaCloudConnections>,
    http: reqwest::Client,
    pages_url: Url,
}

impl SignedInAccounts {
    pub fn new(connections: Arc<NessaCloudConnections>, pages_url: Url) -> reqwest::Result<Self> {
        Ok(Self {
            connections,
            http: service_client("Nessa-Pages", SERVICE_ANSWERS_WITHIN)?,
            pages_url,
        })
    }

    pub(in crate::nessa_cloud) async fn service(
        &self,
    ) -> Result<(HttpPages, Account), AccountProblem> {
        let (_, access) = self
            .connections
            .account_access()
            .await
            .map_err(|problem| match problem {
                CloudError::VaultLocked => AccountProblem::Locked,
                _ => AccountProblem::Unavailable,
            })?
            .ok_or(AccountProblem::NotConnected)?;
        Ok((
            HttpPages::new(
                self.http.clone(),
                self.pages_url.clone(),
                Zeroizing::new(access.token.as_str().to_owned()),
            ),
            Account {
                id: access.account,
                username: access.username,
                badge: access.tier == CloudTier::Free,
            },
        ))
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
