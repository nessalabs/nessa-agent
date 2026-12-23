use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use nessa_auth::application::ports::Clock;
use nessa_cloud_client::CallError;
use nessa_cloud_contract::DeviceKind;
use nessa_device_pairing::application::MachineName;
use nessa_timer::clock;

use crate::nessa_cloud::application::HeldConnections;
use crate::nessa_cloud::directory::application::{cause, AccountDevices};
use crate::nessa_cloud::domain::listed_name;

const ASKS_AGAIN_AFTER_MS: u64 = 30_000;
const NAMES_STAY_FRESH_MS: u64 = 5 * 60_000;
const LONGEST_WAIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedKind {
    Computer,
    Phone,
    Server,
}

impl NamedKind {
    fn of(kind: DeviceKind) -> Self {
        match kind {
            DeviceKind::Phone => Self::Phone,
            DeviceKind::Computer | DeviceKind::Browser => Self::Computer,
        }
    }

    pub fn of_platform(platform: &str) -> Self {
        if platform == "linux" {
            Self::Server
        } else {
            Self::Computer
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDevice {
    pub device: String,
    pub name: String,
    pub kind: NamedKind,
}

#[derive(Default)]
struct Listed {
    account: String,
    asked_at_ms: Option<u64>,
    devices: BTreeMap<String, NamedDevice>,
}

pub struct ThisDevice {
    pub machine: Arc<dyn MachineName>,
    pub platform: &'static str,
}

pub struct KnownDevices {
    this: ThisDevice,
    names: Arc<dyn AccountDevices>,
    connections: HeldConnections,
    clock: Arc<dyn Clock>,
    listed: Mutex<Listed>,
}

fn unnamed(device: &str) -> NamedDevice {
    let ending = device.get(device.len().saturating_sub(4)..).unwrap_or("");
    NamedDevice {
        device: device.to_owned(),
        name: format!("Device {ending}"),
        kind: NamedKind::Computer,
    }
}

impl KnownDevices {
    pub fn new(
        this: ThisDevice,
        names: Arc<dyn AccountDevices>,
        connections: HeldConnections,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            this,
            names,
            connections,
            clock,
            listed: Mutex::default(),
        }
    }

    pub fn this_one(&self, device: &str) -> NamedDevice {
        let name = self.this.machine.machine_name();
        let unnamed = unnamed(device);
        NamedDevice {
            name: listed_name(name),
            kind: NamedKind::of_platform(self.this.platform),
            device: unnamed.device,
        }
    }

    pub async fn named(&self, devices: &[&str]) -> Vec<NamedDevice> {
        self.looks_up(devices).await;
        let listed = self.listed();
        devices
            .iter()
            .map(|device| match listed.devices.get(*device) {
                Some(known) => known.clone(),
                None => unnamed(device),
            })
            .collect()
    }

    fn listed(&self) -> MutexGuard<'_, Listed> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn looks_up(&self, devices: &[&str]) {
        if devices.is_empty() {
            return;
        }
        let found = clock::timeout(LONGEST_WAIT, self.finds(devices)).await;
        match found {
            Err(_) | Ok(Ok(None)) => {}
            Ok(Ok(Some((account, found)))) => {
                let mut listed = self.listed();
                if listed.account == account {
                    listed.devices = found
                        .into_iter()
                        .map(|one| (one.device.clone(), one))
                        .collect();
                }
            }
            Ok(Err(problem)) => tracing::warn!(
                cause = cause(&problem),
                "the names of this account's devices could not be read"
            ),
        }
    }

    async fn finds(
        &self,
        devices: &[&str],
    ) -> Result<Option<(String, Vec<NamedDevice>)>, CallError> {
        let Ok(Some(held)) = self.connections.holds().await else {
            return Ok(None);
        };
        let account = held.pass().session().account.clone();
        if !self.asks_now(&account, devices) {
            return Ok(None);
        }
        let listed = self.names.list(&held).await?;
        let found = listed.devices.into_iter().map(|one| NamedDevice {
            kind: NamedKind::of(one.kind),
            device: one.device,
            name: one.name,
        });
        Ok(Some((account, found.collect())))
    }

    fn asks_now(&self, account: &str, devices: &[&str]) -> bool {
        let now_ms = self.clock.unix_milliseconds();
        let mut listed = self.listed();
        if listed.account != account {
            *listed = Listed {
                account: account.to_owned(),
                ..Listed::default()
            };
        }
        let knows_all = devices.iter().all(|one| listed.devices.contains_key(*one));
        let pause_ms = if knows_all {
            NAMES_STAY_FRESH_MS
        } else {
            ASKS_AGAIN_AFTER_MS
        };
        let asks = listed
            .asked_at_ms
            .is_none_or(|at| now_ms.saturating_sub(at) >= pause_ms);
        if asks {
            listed.asked_at_ms = Some(now_ms);
        }
        asks
    }
}
