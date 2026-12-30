use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::{SignedIn as AccountSignedIn, StoreProblem};
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_copies::application::{SignIns, SignedIn, Span};
use nessa_copies::domain::SignInProblem;

pub struct CopySignIns {
    pub signed_in: Arc<AccountSignedIn>,
    pub calls: CloudCalls,
}

#[async_trait]
impl SignIns for CopySignIns {
    async fn current(&self) -> Result<Option<SignedIn>, SignInProblem> {
        let Some(holding) =
            self.signed_in
                .hold_current()
                .await
                .map_err(|problem| match problem {
                    StoreProblem::Locked => SignInProblem::VaultLocked,
                    StoreProblem::Unavailable => SignInProblem::StorageUnavailable,
                })?
        else {
            return Ok(None);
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
