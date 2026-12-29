use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use nessa_account_key::application::{DeviceView, Holding};
use nessa_auth_ports::application::ports::Clock;
use nessa_cloud_client::CallError;
use nessa_cloud_contract::{Device, DeviceKind};
use nessa_device_pairing::application::MachineName;
use nessa_timer::clock;

use crate::nessa_cloud::application::HeldConnections;
use crate::nessa_cloud::directory::application::{cause, AccountDevices};
use crate::nessa_cloud::domain::{listed_name, shown_name};

const ASKS_AGAIN_AFTER_MS: u64 = 30_000;
const NAMES_STAY_FRESH_MS: u64 = 5 * 60_000;
const LONGEST_WAIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedKind {
    Computer,
    Phone,
    Browser,
}

impl NamedKind {
    fn of(kind: DeviceKind) -> Self {
        match kind {
            DeviceKind::Phone => Self::Phone,
            DeviceKind::Computer => Self::Computer,
            DeviceKind::Browser => Self::Browser,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDevice {
    pub device: String,
    pub name: String,
    pub kind: NamedKind,
}

impl From<Device> for NamedDevice {
    fn from(listed: Device) -> Self {
        let known = unnamed(&listed.device);
        Self {
            kind: NamedKind::of(listed.kind),
            name: shown_name(&listed.name).unwrap_or(known.name),
            device: listed.device,
        }
    }
}

#[derive(Default)]
struct Listed {
    account: String,
    asked_at_ms: Option<u64>,
    devices: BTreeMap<String, NamedDevice>,
}

pub struct KnownDevices {
    machine: Arc<dyn MachineName>,
    names: Arc<dyn AccountDevices>,
    connections: HeldConnections,
    clock: Arc<dyn Clock>,
    listed: Mutex<Listed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountDeviceView {
    pub named: NamedDevice,
    pub is_this_one: bool,
    pub opens: Option<bool>,
    pub let_in_by_nessa_ms: Option<u64>,
    pub is_signed_in: bool,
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
        machine: Arc<dyn MachineName>,
        names: Arc<dyn AccountDevices>,
        connections: HeldConnections,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            machine,
            names,
            connections,
            clock,
            listed: Mutex::default(),
        }
    }

    pub fn this_one(&self, device: &str) -> NamedDevice {
        let known = unnamed(device);
        NamedDevice {
            name: shown_name(&listed_name(self.machine.machine_name())).unwrap_or(known.name),
            ..known
        }
    }

    pub async fn all(
        &self,
        holding: &Arc<Holding>,
        may_open: Option<Vec<DeviceView>>,
    ) -> Result<Vec<AccountDeviceView>, CallError> {
        let this = &holding.pass().session().device;
        let mut signed_in = self.names.list(holding).await?.devices;
        let others_open = may_open.as_ref().map(|_| false);
        let mut devices: Vec<_> = may_open
            .into_iter()
            .flatten()
            .map(|one| {
                let at = signed_in
                    .iter()
                    .position(|other| other.device == one.device);
                let listed = at.map(|at| NamedDevice::from(signed_in.remove(at)));
                AccountDeviceView {
                    is_this_one: one.this,
                    opens: Some(true),
                    let_in_by_nessa_ms: one.let_in_by_nessa_ms,
                    is_signed_in: listed.is_some(),
                    named: match listed {
                        _ if one.this => self.this_one(&one.device),
                        Some(listed) => listed,
                        None => unnamed(&one.device),
                    },
                }
            })
            .collect();
        devices.extend(signed_in.into_iter().map(|one| AccountDeviceView {
            is_this_one: one.device == *this,
            opens: others_open,
            let_in_by_nessa_ms: None,
            is_signed_in: true,
            named: if one.device == *this {
                self.this_one(this)
            } else {
                one.into()
            },
        }));
        Ok(devices)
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
        let found = listed.devices.into_iter().map(NamedDevice::from);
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
