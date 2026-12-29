use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;
use nessa_cloud_client::CallError;
use nessa_cloud_contract::{Device, DeviceList};

use crate::nessa_cloud::directory::domain::Reached;

#[derive(Clone, Copy, Debug)]
pub struct NewDescription<'a> {
    pub revision: u64,
    pub name: &'a str,
    pub reach: Option<(&'a Reached, u64)>,
}

#[async_trait]
pub trait AccountDevices: Send + Sync {
    fn service_now_ms(&self) -> u64;

    async fn list(&self, holding: &Arc<Holding>) -> Result<DeviceList, CallError>;

    async fn describe(
        &self,
        holding: &Arc<Holding>,
        description: NewDescription<'_>,
    ) -> Result<Device, CallError>;

    async fn remove(&self, holding: &Arc<Holding>, sign_in: &str) -> Result<(), CallError>;
}

pub fn cause(error: &CallError) -> &'static str {
    use nessa_cloud_client::CallProblem as Problem;
    match error.problem() {
        Problem::NotReached | Problem::NoAnswer | Problem::Unavailable => "offline",
        Problem::SlowDown { .. } => "slow_down",
        Problem::SignInRequired | Problem::SignInEnded => "signed_out",
        Problem::ClockOff => "clock_off",
        Problem::AnswerTooLarge | Problem::AnswerNotUnderstood => "invalid_response",
        _ => "refused",
    }
}
