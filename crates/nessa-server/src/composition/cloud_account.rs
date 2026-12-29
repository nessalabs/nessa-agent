use std::sync::Arc;

use nessa_account_sign_in::{
    application::SignedIn,
    infrastructure::{cloud::CloudCalls, os::OsEntropy},
};
use nessa_auth::application::ports::Clock;
use nessa_device_pairing::infrastructure::HostMachineName;
use nessa_gateway_cloud::nessa_cloud::{
    application::{CloudAudit, HeldConnections},
    directory::application::{AccountDevices, DeviceRemover, KnownDevices},
};
use nessa_gateway_cloud::DevicesParts;

pub(super) struct Inputs {
    pub(super) connections: HeldConnections,
    pub(super) devices: Arc<dyn AccountDevices>,
    pub(super) audit: Arc<dyn CloudAudit>,
    pub(super) calls: CloudCalls,
    pub(super) clock: Arc<dyn Clock>,
}

#[derive(Clone)]
pub(super) struct CloudAccount {
    pub(super) devices: Arc<DevicesParts>,
    pub(super) signed_in: Arc<SignedIn>,
    pub(super) calls: CloudCalls,
    pub(super) entropy: Arc<OsEntropy>,
}

pub(super) fn compose(inputs: Inputs) -> CloudAccount {
    let Inputs {
        connections,
        devices,
        audit,
        calls,
        clock,
    } = inputs;
    let signed_in = connections.signed_in.clone();
    CloudAccount {
        devices: Arc::new(DevicesParts {
            signed_in: signed_in.clone(),
            devices: Arc::new(KnownDevices::new(
                Arc::new(HostMachineName),
                devices.clone(),
                connections,
                clock.clone(),
            )),
            remover: Arc::new(DeviceRemover::new(devices, audit, clock)),
        }),
        signed_in,
        calls,
        entropy: Arc::new(OsEntropy),
    }
}
