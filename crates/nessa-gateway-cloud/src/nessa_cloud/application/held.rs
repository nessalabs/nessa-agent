use std::sync::Arc;

use nessa_account_sign_in::application::{Holding, SignedIn, StoreProblem};

use super::CloudError;

#[derive(Clone)]
pub struct HeldConnections {
    pub signed_in: Arc<SignedIn>,
}

impl HeldConnections {
    pub async fn holds(&self) -> Result<Option<Arc<Holding>>, CloudError> {
        let looked = self.signed_in.pass().await;
        let pass = looked.map_err(|problem| match problem {
            StoreProblem::Locked => CloudError::VaultLocked,
            _ => CloudError::StorageUnavailable,
        })?;
        Ok(pass.and_then(|pass| pass.holds().ok()))
    }
}
