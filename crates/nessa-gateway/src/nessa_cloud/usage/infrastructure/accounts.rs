use std::sync::Arc;

use async_trait::async_trait;

use crate::nessa_cloud::application::{CloudError, NessaCloudConnections};
use crate::nessa_cloud::domain::AccountAccess;
use crate::nessa_cloud::usage::{UsageAccounts, UsageRefusal};

pub struct ConnectedUsageAccounts(pub Arc<NessaCloudConnections>);

#[async_trait]
impl UsageAccounts for ConnectedUsageAccounts {
    async fn connected(&self) -> Result<AccountAccess, UsageRefusal> {
        match self.0.account_access().await {
            Ok(Some((_, access))) => Ok(access),
            Ok(None) => Err(UsageRefusal::NotConnected),
            Err(CloudError::VaultLocked) => Err(UsageRefusal::VaultLocked),
            Err(
                CloudError::StorageUnavailable
                | CloudError::AuditUnavailable
                | CloudError::CallbackUnavailable,
            ) => Err(UsageRefusal::Unavailable),
        }
    }
}
