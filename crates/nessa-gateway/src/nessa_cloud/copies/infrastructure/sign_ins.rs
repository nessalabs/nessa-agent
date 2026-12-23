use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{Over, SignedIn as AccountSignedIn, StoreProblem};
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_copies::application::{SignIns, SignedIn, Span};
use nessa_copies::domain::KeyProblem;

pub struct CopySignIns {
    pub signed_in: Arc<AccountSignedIn>,
    pub calls: CloudCalls,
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
            calls: Arc::new(self.calls.with(holding.pass().clone())),
            span: Span {
                vault: holding.generation(),
                sign_in: holding.pass().number(),
            },
        }))
    }
}
