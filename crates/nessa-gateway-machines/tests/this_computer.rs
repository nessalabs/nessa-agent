use std::sync::Arc;

use nessa_contract_machines::methods::MachinesGetOverview;
use nessa_gateway_frame::testing::{ask, owner, person};
use nessa_gateway_machines::devices::application::{Devices, MachineProbe};
use nessa_gateway_machines::ThisComputerArea;
use nessa_protocol::lease::{MachineDisk, MachineReport};
use serde_json::json;

struct Hub;
impl MachineProbe for Hub {
    fn read(&self) -> Option<MachineReport> {
        Some(MachineReport {
            hostname: "studio".into(),
            os: "macos".into(),
            os_version: "26.1".into(),
            arch: "aarch64".into(),
            cpus: 12,
            cpu_permille: 230,
            memory_total_bytes: 48,
            memory_used_bytes: 14,
            disk_total_bytes: 1000,
            disk_used_bytes: 400,
            disks: vec![MachineDisk {
                mount: "/".into(),
                total_bytes: 1000,
                used_bytes: 400,
            }],
        })
    }
}

struct Unreadable;

impl MachineProbe for Unreadable {
    fn read(&self) -> Option<MachineReport> {
        None
    }
}

#[tokio::test]
async fn devices_list_names_the_hub() {
    let devices = Arc::new(Devices::new(Arc::new(Hub)));
    let area = ThisComputerArea {
        devices: devices.clone(),
    };
    let me = owner(person("p1", "o1"));
    let hub = ask::<MachinesGetOverview>(&area, &me, json!({}))
        .await
        .unwrap();
    assert_eq!(
        hub,
        json!({
            "hub": {
                "hostname": "studio", "os": "macos", "osVersion": "26.1",
                "arch": "aarch64", "cpus": 12, "cpuPermille": 230,
                "memoryTotalBytes": 48, "memoryUsedBytes": 14,
                "diskTotalBytes": 1000, "diskUsedBytes": 400,
                "disks": [{"mount": "/", "totalBytes": 1000, "usedBytes": 400}],
            },
        })
    );
    devices.listening("127.0.0.1:47650".parse().unwrap());
    let listed = ask::<MachinesGetOverview>(&area, &me, json!({}))
        .await
        .unwrap();
    assert_eq!(listed["listening"], "127.0.0.1:47650");
}

#[tokio::test]
async fn a_computer_that_cannot_be_read_is_left_out() {
    let devices = Arc::new(Devices::new(Arc::new(Unreadable)));
    let me = owner(person("p1", "o1"));
    let listed = ask::<MachinesGetOverview>(&ThisComputerArea { devices }, &me, json!({})).await;
    assert_eq!(listed, Ok(json!({})));
}
