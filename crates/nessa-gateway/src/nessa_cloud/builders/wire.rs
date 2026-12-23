use std::sync::Arc;

use async_trait::async_trait;
use nessa_builders::domain::PagesProblem;
use nessa_builders::infrastructure::{OneSignIn, PageSignIns};
use nessa_publish::application::AccountProblem;

use crate::nessa_cloud::publish::SignedInAccounts;

pub struct SignedInWire {
    accounts: Arc<SignedInAccounts>,
}

impl SignedInWire {
    pub fn new(accounts: Arc<SignedInAccounts>) -> Self {
        Self { accounts }
    }
}

#[async_trait]
impl PageSignIns for SignedInWire {
    async fn current(&self) -> Result<OneSignIn, PagesProblem> {
        let calls = self.accounts.calls().await;
        let calls = calls.map_err(|problem| match problem {
            AccountProblem::Locked => PagesProblem::Locked,
            AccountProblem::NotConnected => PagesProblem::NotConnected,
            AccountProblem::Unavailable => PagesProblem::Unavailable,
        })?;
        Ok(OneSignIn {
            account: calls.pass().session().account.clone(),
            calls: Arc::new(calls),
        })
    }
}
