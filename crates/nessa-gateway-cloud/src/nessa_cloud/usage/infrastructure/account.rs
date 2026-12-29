use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_cloud_client::{CallProblem, Target};
use nessa_cloud_contract::Account;

use crate::nessa_cloud::usage::{UsageRefusal, UsageService};

pub struct CloudAccountRecord(pub CloudCalls);

#[async_trait]
impl UsageService for CloudAccountRecord {
    async fn account(&self, holding: &Arc<Holding>) -> Result<Account, UsageRefusal> {
        let me = Target::of(&["accounts", "me"]).map_err(|_| UsageRefusal::Unavailable)?;
        let read = self.0.of(holding).read(me).await;
        read.map_err(|error| match error.problem() {
            CallProblem::SignInRequired | CallProblem::SignInEnded => UsageRefusal::NotConnected,
            _ => UsageRefusal::Unavailable,
        })
    }
}
