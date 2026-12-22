use std::sync::Arc;

use async_trait::async_trait;
use nessa_protocol::nessa_cloud::devices::{DeviceKind, ListedDevice};

use crate::nessa_cloud::account_key::application::{DeviceNames, NamedDevice, NamedKind};
use crate::nessa_cloud::directory::application::DevicesError;
use crate::nessa_cloud::directory::infrastructure::SignedDevicesHttpClient;
use crate::nessa_cloud::domain::{GatewayPublicKey, VerifiedCloudConnection};

pub struct SignedDeviceNames {
    pub client: Arc<SignedDevicesHttpClient>,
    pub devices_url: String,
}

#[async_trait]
impl DeviceNames for SignedDeviceNames {
    async fn list(
        &self,
        connection: &VerifiedCloudConnection,
    ) -> Result<Vec<NamedDevice>, DevicesError> {
        let listed = self
            .client
            .gateways(&self.devices_url, connection.admission_token())
            .await?;
        let user = connection.account().user_id();
        Ok(listed.iter().filter_map(|one| named(one, user)).collect())
    }
}

fn named(listed: &ListedDevice, user: &str) -> Option<NamedDevice> {
    let (record, signature, _) = listed.record(user)?;
    if record.kind != DeviceKind::Gateway
        || record.validate().is_err()
        || !record.verify_account_signature(&signature)
    {
        return None;
    }
    Some(NamedDevice {
        device: GatewayPublicKey::from_bytes(record.account_key).device_id(),
        kind: NamedKind::of_platform(&record.platform),
        name: record.name,
    })
}
