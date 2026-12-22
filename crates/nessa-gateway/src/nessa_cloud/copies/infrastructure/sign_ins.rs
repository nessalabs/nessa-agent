use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{SignedIn as AccountSignedIn, StoreProblem};
use nessa_copies::application::SignIns;
use nessa_copies::domain::{KeyProblem, SignedIn};
use url::Url;

pub struct CopySignIns {
    pub signed_in: Arc<AccountSignedIn>,
    pub base: Url,
}

#[async_trait]
impl SignIns for CopySignIns {
    async fn current(&self) -> Result<Option<SignedIn>, KeyProblem> {
        let session = self
            .signed_in
            .look()
            .await
            .map_err(|problem| match problem {
                StoreProblem::Locked => KeyProblem::VaultLocked,
                _ => KeyProblem::Unavailable,
            })?;
        let Some(session) = session else {
            return Ok(None);
        };
        let sign_in = self.signed_in.sign_in();
        let sign_in = sign_in
            .filter(|one| one.session == session)
            .ok_or(KeyProblem::Unavailable)?;
        Ok(Some(SignedIn {
            account: session.account,
            gateway: session.device,
            base: self.base.clone(),
            token: sign_in.token,
        }))
    }
}
