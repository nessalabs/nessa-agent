use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::Over;
use nessa_cloud_contract::AccountUsage;

use crate::nessa_cloud::application::{CloudError, HeldConnections};
use crate::nessa_cloud::domain::AccountToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageRefusal {
    VaultLocked,
    NotConnected,
    Unavailable,
}

#[async_trait]
pub trait UsageService: Send + Sync {
    async fn usage(&self, token: &AccountToken) -> Result<AccountUsage, UsageRefusal>;
}

pub struct CloudUsageReader {
    connections: HeldConnections,
    service: Arc<dyn UsageService>,
}

fn over(over: Over) -> UsageRefusal {
    match over {
        Over::VaultLocked => UsageRefusal::VaultLocked,
        Over::SignedOut => UsageRefusal::NotConnected,
    }
}

impl CloudUsageReader {
    pub fn new(connections: HeldConnections, service: Arc<dyn UsageService>) -> Self {
        Self {
            connections,
            service,
        }
    }

    pub async fn read(&self) -> Result<AccountUsage, UsageRefusal> {
        let held = self.connections.holds().await;
        let held = held
            .map_err(|problem| match problem {
                CloudError::VaultLocked => UsageRefusal::VaultLocked,
                _ => UsageRefusal::Unavailable,
            })?
            .ok_or(UsageRefusal::NotConnected)?;
        let access = held.connection.account_access();
        let access = access.ok_or(UsageRefusal::NotConnected)?;
        let asking = self.service.usage(&access.token);
        let usage = held.holding.while_it_lasts(asking).await.map_err(over)?;
        held.holding.may_go_on().map_err(over)?;
        usage.and_then(|usage| {
            (usage.account == access.account)
                .then_some(usage)
                .ok_or(UsageRefusal::Unavailable)
        })
    }
}
