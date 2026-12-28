use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::MachinesGetOverview;
use nessa_contract_machines::methods::MachinesGetOverviewError;
use nessa_contract_machines::shapes::{DeviceDisk, DeviceMachine, MachinesGetOverviewResult};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::NoParams;
use nessa_protocol::lease::MachineReport;

use crate::devices::application::Devices;

pub struct ThisComputerArea {
    pub devices: Arc<Devices>,
}

impl ThisComputerArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<MachinesGetOverview, _>(&Arc::new(self))
    }
}

#[async_trait]
impl Handle<MachinesGetOverview> for ThisComputerArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<MachinesGetOverviewResult, Refused<MachinesGetOverviewError>> {
        let found = self.devices.list().await;
        Ok(MachinesGetOverviewResult {
            hub: found.hub.map(machine),
            listening: found.listening.map(|address| address.to_string()),
        })
    }
}

fn machine(report: MachineReport) -> DeviceMachine {
    let disks = report.disks.into_iter().map(|disk| DeviceDisk {
        mount: disk.mount,
        total_bytes: disk.total_bytes,
        used_bytes: disk.used_bytes,
    });
    DeviceMachine {
        hostname: report.hostname,
        os: report.os,
        os_version: report.os_version,
        arch: report.arch,
        cpus: u64::from(report.cpus),
        cpu_permille: u64::from(report.cpu_permille),
        memory_total_bytes: report.memory_total_bytes,
        memory_used_bytes: report.memory_used_bytes,
        disk_total_bytes: report.disk_total_bytes,
        disk_used_bytes: report.disk_used_bytes,
        disks: Some(disks.collect()),
    }
}
