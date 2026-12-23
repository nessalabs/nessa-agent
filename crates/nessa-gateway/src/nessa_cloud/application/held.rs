use std::sync::Arc;

use nessa_account_key::application::{Holding, SignedIn, StoreProblem};

use super::{CloudConnectionStore, CloudError, StoreError};
use crate::nessa_cloud::domain::VerifiedCloudConnection;

#[derive(Clone)]
pub struct HeldConnections {
    pub signed_in: Arc<SignedIn>,
    pub store: Arc<dyn CloudConnectionStore>,
}

pub struct HeldConnection {
    pub holding: Arc<Holding>,
    pub connection: VerifiedCloudConnection,
}

impl HeldConnections {
    pub async fn holds(&self) -> Result<Option<HeldConnection>, CloudError> {
        let looked = self.signed_in.pass().await;
        let pass = looked.map_err(|problem| match problem {
            StoreProblem::Locked => CloudError::VaultLocked,
            _ => CloudError::StorageUnavailable,
        })?;
        let Some(holding) = pass.and_then(|pass| pass.holds().ok()) else {
            return Ok(None);
        };
        let loaded = self.store.load(holding.generation()).await;
        let connection = loaded.map_err(|problem| match problem {
            StoreError::Locked => CloudError::VaultLocked,
            StoreError::Unavailable => CloudError::StorageUnavailable,
        })?;
        let its_own = connection.filter(|connection| {
            connection.account().user_id() == holding.pass().session().account
        });
        Ok(its_own.map(|connection| HeldConnection {
            holding,
            connection,
        }))
    }
}
