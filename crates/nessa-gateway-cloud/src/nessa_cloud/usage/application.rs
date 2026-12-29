use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::{Holding, Over};
use nessa_cloud_contract::Account;

use crate::nessa_cloud::application::{CloudError, HeldConnections};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageRefusal {
    VaultLocked,
    NotConnected,
    Unavailable,
}

#[async_trait]
pub trait UsageService: Send + Sync {
    async fn account(&self, holding: &Arc<Holding>) -> Result<Account, UsageRefusal>;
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

    pub async fn read(&self) -> Result<Account, UsageRefusal> {
        let held = self.connections.holds().await;
        let holding = held
            .map_err(|problem| match problem {
                CloudError::VaultLocked => UsageRefusal::VaultLocked,
                _ => UsageRefusal::Unavailable,
            })?
            .ok_or(UsageRefusal::NotConnected)?;
        let read = self.service.account(&holding).await;
        holding.may_go_on().map_err(over)?;
        read.and_then(|account| {
            (account.account == holding.pass().session().account)
                .then_some(account)
                .ok_or(UsageRefusal::Unavailable)
        })
    }
}
