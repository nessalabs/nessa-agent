use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::AccountUsage;

use crate::nessa_cloud::domain::{AccountAccess, AccountToken};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageRefusal {
    VaultLocked,
    NotConnected,
    Unavailable,
}

#[async_trait]
pub trait UsageAccounts: Send + Sync {
    async fn connected(&self) -> Result<AccountAccess, UsageRefusal>;
}

#[async_trait]
pub trait UsageService: Send + Sync {
    async fn usage(&self, token: &AccountToken) -> Result<AccountUsage, UsageRefusal>;
}

pub struct CloudUsageReader {
    accounts: Arc<dyn UsageAccounts>,
    service: Arc<dyn UsageService>,
}

impl CloudUsageReader {
    pub fn new(accounts: Arc<dyn UsageAccounts>, service: Arc<dyn UsageService>) -> Self {
        Self { accounts, service }
    }

    pub async fn read(&self) -> Result<AccountUsage, UsageRefusal> {
        let asked = self.accounts.connected().await?;
        let usage = self.service.usage(&asked.token).await;
        let now = self.accounts.connected().await?;
        if now != asked {
            return Err(UsageRefusal::NotConnected);
        }
        usage.and_then(|usage| {
            (usage.account == asked.account)
                .then_some(usage)
                .ok_or(UsageRefusal::Unavailable)
        })
    }
}
