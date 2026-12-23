use async_trait::async_trait;
use nessa_cloud_client::{contract::DeviceList, CallProblem, SignedInClient};
use nessa_gateway::nessa_cloud::application::{AccountDevices, DevicesUnread};

pub(super) struct OwnDevices<Current>(pub(super) Current);

#[async_trait]
impl<Current> AccountDevices for OwnDevices<Current>
where
    Current: Fn() -> Option<SignedInClient> + Send + Sync,
{
    async fn read_now(&self) -> Result<DeviceList, DevicesUnread> {
        let client = (self.0)().ok_or(DevicesUnread::SignedOut)?;
        client
            .devices()
            .await
            .map_err(|error| match error.problem() {
                CallProblem::SignInRequired | CallProblem::SignInEnded => DevicesUnread::SignedOut,
                _ => DevicesUnread::Unavailable,
            })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/own_devices.rs"]
mod tests;
