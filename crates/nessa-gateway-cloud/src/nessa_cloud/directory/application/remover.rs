use std::sync::Arc;

use nessa_account_sign_in::application::Holding;
use nessa_auth_ports::application::ports::Clock;
use nessa_cloud_client::{Applied, CallError};

use super::directory::operation_id;
use super::ports::{cause, AccountDevices};
use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
};

#[derive(Debug)]
pub enum RemovalProblem {
    ThisDevice,
    AuditUnavailable,
    Unconfirmed,
    Call(CallError),
}

impl From<CallError> for RemovalProblem {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}

impl From<AuditUnavailable> for RemovalProblem {
    fn from(_: AuditUnavailable) -> Self {
        Self::AuditUnavailable
    }
}

pub struct DeviceRemover {
    devices: Arc<dyn AccountDevices>,
    audit: Arc<dyn CloudAudit>,
    clock: Arc<dyn Clock>,
}

impl DeviceRemover {
    pub fn new(
        devices: Arc<dyn AccountDevices>,
        audit: Arc<dyn CloudAudit>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            devices,
            audit,
            clock,
        }
    }

    fn operation_id(&self) -> String {
        operation_id("remove-device", self.clock.unix_milliseconds())
    }

    pub async fn remove(
        &self,
        caller: CloudCaller,
        holding: &Arc<Holding>,
        device: &str,
    ) -> Result<(), RemovalProblem> {
        if holding.pass().session().device == device {
            let device = device.to_owned();
            self.records_refusal(caller, device, "this_device").await;
            return Err(RemovalProblem::ThisDevice);
        }
        let listed = self.devices.list(holding).await?.devices;
        let operation_id = self.operation_id();
        let record = |event| CloudAuditRecord {
            operation_id: operation_id.clone(),
            caller: caller.clone(),
            event,
        };
        let Some(one) = listed.into_iter().find(|one| one.device == device) else {
            let device = device.to_owned();
            let gone = record(CloudAuditEvent::DeviceNotSignedIn { device });
            let recorded = self.audit.record(&gone).await;
            return recorded.map_err(|_| RemovalProblem::Unconfirmed);
        };
        let device = one.device;
        let requested = CloudAuditEvent::DeviceRemovalRequested {
            device: device.clone(),
        };
        self.audit.record(&record(requested)).await?;
        let ended = self.devices.remove(holding, &one.sign_in).await;
        let event = match &ended {
            Ok(()) => CloudAuditEvent::DeviceRemoved { device },
            Err(error) if error.applied() == Applied::Unknown => {
                CloudAuditEvent::DeviceRemovalUnconfirmed {
                    device,
                    cause: cause(error),
                }
            }
            Err(error) => CloudAuditEvent::DeviceRemovalFailed {
                device,
                cause: cause(error),
            },
        };
        let recorded = self.audit.record(&record(event)).await;
        match ended {
            Err(error) if error.applied() == Applied::No => Err(error.into()),
            Ok(()) if recorded.is_ok() => Ok(()),
            _ => Err(RemovalProblem::Unconfirmed),
        }
    }

    pub async fn records_refusal(&self, caller: CloudCaller, device: String, cause: &'static str) {
        let refused = CloudAuditRecord {
            operation_id: self.operation_id(),
            caller,
            event: CloudAuditEvent::DeviceRemovalFailed { device, cause },
        };
        if self.audit.record(&refused).await.is_err() {
            tracing::warn!("a refusal to remove a device was not recorded");
        }
    }
}
