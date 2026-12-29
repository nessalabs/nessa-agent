use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_cloud_client::{CallError, CloudClient, ReachClaim};
use nessa_cloud_contract::{Device, DeviceList};

use crate::nessa_cloud::directory::application::{AccountDevices, NewDescription};

pub struct CloudDevices {
    pub cloud: CloudClient,
    pub calls: CloudCalls,
}

#[async_trait]
impl AccountDevices for CloudDevices {
    fn service_now_ms(&self) -> u64 {
        self.cloud.service_now_ms()
    }

    async fn list(&self, holding: &Arc<Holding>) -> Result<DeviceList, CallError> {
        self.calls.of(holding).devices().await
    }

    async fn describe(
        &self,
        holding: &Arc<Holding>,
        description: NewDescription<'_>,
    ) -> Result<Device, CallError> {
        let client = self.calls.of(holding);
        let reach = match description.reach {
            Some((reached, sequence)) => Some(
                client
                    .signed_reach(ReachClaim {
                        relay: &reached.relay,
                        native_key: &reached.native_key,
                        sequence,
                    })
                    .await?,
            ),
            None => None,
        };
        client
            .describe_device(
                self.cloud.request_id()?,
                description.revision,
                description.name,
                reach,
            )
            .await
    }

    async fn remove(&self, holding: &Arc<Holding>, sign_in: &str) -> Result<(), CallError> {
        self.calls.of(holding).remove_device(sign_in).await
    }
}
