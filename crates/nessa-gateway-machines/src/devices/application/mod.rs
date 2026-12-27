use nessa_protocol::lease::MachineReport;
use std::{net::SocketAddr, sync::Arc, sync::OnceLock, time::Duration};

pub const MACHINE_READ_LIMIT: Duration = Duration::from_secs(2);

pub trait MachineProbe: Send + Sync {
    fn read(&self) -> Option<MachineReport>;
}

pub async fn read_machine(probe: &Arc<dyn MachineProbe>) -> Option<MachineReport> {
    let probe = probe.clone();
    nessa_timer::clock::timeout(
        MACHINE_READ_LIMIT,
        nessa_telemetry::blocking(move || probe.read()),
    )
    .await
    .ok()?
    .ok()
    .flatten()
    .filter(MachineReport::is_bounded)
}

pub struct DeviceList {
    pub hub: Option<MachineReport>,
    pub listening: Option<SocketAddr>,
}

pub struct Devices {
    hub: Arc<dyn MachineProbe>,
    listening: OnceLock<SocketAddr>,
}

impl Devices {
    pub fn new(hub: Arc<dyn MachineProbe>) -> Self {
        Self {
            hub,
            listening: OnceLock::new(),
        }
    }

    pub fn listening(&self, address: SocketAddr) {
        let _ = self.listening.set(address);
    }

    pub async fn list(&self) -> DeviceList {
        DeviceList {
            hub: read_machine(&self.hub).await,
            listening: self.listening.get().copied(),
        }
    }
}
