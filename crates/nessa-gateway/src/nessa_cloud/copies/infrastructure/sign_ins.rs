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

const MOST_LOOKS: usize = 4;

#[async_trait]
impl SignIns for CopySignIns {
    async fn current(&self) -> Result<Option<SignedIn>, KeyProblem> {
        for _ in 0..MOST_LOOKS {
            let looked = self.signed_in.look().await;
            let session = looked.map_err(|problem| match problem {
                StoreProblem::Locked => KeyProblem::VaultLocked,
                _ => KeyProblem::StorageUnavailable,
            })?;
            let Some(session) = session else {
                return Ok(None);
            };
            let sign_in = self.signed_in.sign_in();
            if let Some(sign_in) = sign_in.filter(|one| one.session == session) {
                return Ok(Some(SignedIn {
                    account: session.account,
                    gateway: session.device,
                    base: self.base.clone(),
                    token: sign_in.token,
                }));
            }
        }
        Err(KeyProblem::StorageUnavailable)
    }
}
