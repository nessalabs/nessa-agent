use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{Over, SignedIn as AccountSignedIn, StoreProblem};
use nessa_copies::application::SignIns;
use nessa_copies::domain::{KeyProblem, SignedIn, Span};
use url::Url;

pub struct CopySignIns {
    pub signed_in: Arc<AccountSignedIn>,
    pub base: Url,
}

#[async_trait]
impl SignIns for CopySignIns {
    async fn current(&self) -> Result<Option<SignedIn>, KeyProblem> {
        let looked = self.signed_in.pass().await;
        let pass = looked.map_err(|problem| match problem {
            StoreProblem::Locked => KeyProblem::VaultLocked,
            _ => KeyProblem::StorageUnavailable,
        })?;
        let holding = match pass.map(|pass| pass.holds()) {
            Some(Ok(holding)) => holding,
            Some(Err(Over::VaultLocked)) => return Err(KeyProblem::VaultLocked),
            Some(Err(Over::SignedOut)) | None => return Ok(None),
        };
        let session = holding.pass().session().clone();
        Ok(Some(SignedIn {
            account: session.account,
            gateway: session.device,
            base: self.base.clone(),
            token: holding.token().clone(),
            span: Span {
                vault: holding.generation(),
                sign_in: holding.pass().number(),
            },
        }))
    }
}
