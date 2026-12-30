use std::sync::Arc;

use nessa_account_sign_in::application::{Holding, SignedIn, StoreProblem};

use super::CloudError;

#[derive(Clone)]
pub struct HeldConnections {
    pub signed_in: Arc<SignedIn>,
}

impl HeldConnections {
    pub async fn holds(&self) -> Result<Option<Arc<Holding>>, CloudError> {
        self.signed_in
            .hold_current()
            .await
            .map_err(|problem| match problem {
                StoreProblem::Locked => CloudError::VaultLocked,
                StoreProblem::Unavailable => CloudError::StorageUnavailable,
            })
    }
}
