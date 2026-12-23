use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_compute::{
    application::Compute,
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, Group, GroupName, GroupRequest, Job,
        JobName, JobRead, Machine, Offer, Refusal,
    },
};
use nessa_timer::clock;
use tokio::sync::{RwLock, RwLockReadGuard};
use zeroize::Zeroizing;

pub use nessa_compute::application::Initiator;

use crate::secrets::{SecretStore, SecretUnavailable};

pub const SWEEP_EVERY: Duration = Duration::from_secs(60);

pub struct OfferedKey {
    pub id: Option<Zeroizing<String>>,
    pub key: Zeroizing<String>,
}

#[async_trait]
pub trait AccountMaker: Send + Sync {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AccountAction {
    ConnectAsked,
    Connected,
    ConnectFailed(String),
    DisconnectAsked { machines_known: bool },
    Disconnected,
    DisconnectFailed(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountEvent {
    pub cloud: ComputeCloud,
    pub action: AccountAction,
    pub by: String,
}

#[async_trait]
pub trait AccountAudit: Send + Sync {
    async fn record(&self, event: AccountEvent) -> Result<(), String>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeskError {
    NotConfigured,
    NotConnected,
    AlreadyConnected,
    InUse,
    VaultLocked,
    StorageUnavailable,
    Compute(ComputeError),
}

impl From<ComputeError> for DeskError {
    fn from(error: ComputeError) -> Self {
        Self::Compute(error)
    }
}

impl From<SecretUnavailable> for DeskError {
    fn from(problem: SecretUnavailable) -> Self {
        match problem {
            SecretUnavailable::Locked => Self::VaultLocked,
            SecretUnavailable::Unavailable => Self::StorageUnavailable,
        }
    }
}

fn unrecorded(audit: String) -> DeskError {
    ComputeError::AuditFailed { cause: None, audit }.into()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountStatus {
    pub cloud: ComputeCloud,
    pub connected: bool,
    pub ends_machines_itself: bool,
}

pub struct ComputeAccount {
    pub cloud: ComputeCloud,
    pub ends_machines_itself: bool,
    pub compute: Compute,
    pub entry: Arc<dyn SecretStore>,
    pub maker: Arc<dyn AccountMaker>,
}

struct Desk {
    account: ComputeAccount,
    door: RwLock<()>,
}

impl Desk {
    fn connected(&self) -> Result<&Compute, DeskError> {
        self.account
            .entry
            .read()?
            .map(|_| &self.account.compute)
            .ok_or(DeskError::NotConnected)
    }

    async fn changing(&self) -> Result<(RwLockReadGuard<'_, ()>, &Compute), DeskError> {
        let held = self.door.read().await;
        Ok((held, self.connected()?))
    }
}

pub struct ComputeDesk {
    desks: Vec<Desk>,
    audit: Arc<dyn AccountAudit>,
}

impl ComputeDesk {
    pub fn new(accounts: Vec<ComputeAccount>, audit: Arc<dyn AccountAudit>) -> Self {
        let desk = |account| Desk {
            account,
            door: RwLock::new(()),
        };
        Self {
            desks: accounts.into_iter().map(desk).collect(),
            audit,
        }
    }

    fn desk(&self, cloud: ComputeCloud) -> Result<&Desk, DeskError> {
        self.desks
            .iter()
            .find(|desk| desk.account.cloud == cloud)
            .ok_or(DeskError::NotConfigured)
    }

    pub fn accounts(&self) -> Result<Vec<AccountStatus>, DeskError> {
        self.desks
            .iter()
            .map(|desk| {
                Ok(AccountStatus {
                    cloud: desk.account.cloud,
                    connected: desk.account.entry.read()?.is_some(),
                    ends_machines_itself: desk.account.ends_machines_itself,
                })
            })
            .collect()
    }

    pub async fn connect(
        &self,
        cloud: ComputeCloud,
        offered: OfferedKey,
        by: &str,
    ) -> Result<(), DeskError> {
        let desk = self.desk(cloud)?;
        let _held = desk.door.try_write().map_err(|_| DeskError::InUse)?;
        if desk.account.entry.read()?.is_some() {
            return Err(DeskError::AlreadyConnected);
        }
        self.record(cloud, AccountAction::ConnectAsked, by).await?;
        let saved = match desk.account.maker.make(offered).await {
            Ok(entry) => desk.account.entry.write(&entry).map_err(DeskError::from),
            Err(error) => Err(error.into()),
        };
        if let Err(error) = saved {
            let failed = AccountAction::ConnectFailed(format!("{error:?}"));
            self.record_after(cloud, failed, by).await;
            return Err(error);
        }
        if let Err(error) = self.record(cloud, AccountAction::Connected, by).await {
            desk.account.entry.delete()?;
            return Err(error);
        }
        Ok(())
    }

    pub async fn disconnect(&self, cloud: ComputeCloud, by: &str) -> Result<(), DeskError> {
        let desk = self.desk(cloud)?;
        let _held = desk.door.try_write().map_err(|_| DeskError::InUse)?;
        let compute = match desk.connected() {
            Err(DeskError::NotConnected) => return Ok(()),
            found => found?,
        };
        let machines_known = match compute.groups().await {
            Ok(groups) if groups.is_empty() => true,
            Ok(_) => return Err(DeskError::InUse),
            Err(ComputeError::Refused(Refusal::KeyRefused | Refusal::Account(_))) => false,
            Err(error) => return Err(error.into()),
        };
        self.record(cloud, AccountAction::DisconnectAsked { machines_known }, by)
            .await?;
        if let Err(problem) = desk.account.entry.delete() {
            let failed = AccountAction::DisconnectFailed(format!("{problem:?}"));
            self.record_after(cloud, failed, by).await;
            return Err(problem.into());
        }
        self.record(cloud, AccountAction::Disconnected, by).await
    }

    pub async fn offers(&self, cloud: ComputeCloud) -> Result<Vec<Offer>, DeskError> {
        Ok(self.desk(cloud)?.connected()?.offers().await?)
    }

    pub async fn groups(&self, cloud: ComputeCloud) -> Result<Vec<Group>, DeskError> {
        Ok(self.desk(cloud)?.connected()?.groups().await?)
    }

    pub async fn group(&self, cloud: ComputeCloud, name: &GroupName) -> Result<Group, DeskError> {
        let found = self.desk(cloud)?.connected()?.group(name).await?;
        Ok(found.ok_or(ComputeError::NotFound)?)
    }

    pub async fn start(
        &self,
        cloud: ComputeCloud,
        ask: &GroupRequest,
        by: &Initiator,
    ) -> Result<Group, DeskError> {
        let (_held, compute) = self.desk(cloud)?.changing().await?;
        Ok(compute.start(ask, by, clock::wall_now()).await?)
    }

    pub async fn stop(
        &self,
        cloud: ComputeCloud,
        name: &GroupName,
        by: &Initiator,
    ) -> Result<usize, DeskError> {
        let (_held, compute) = self.desk(cloud)?.changing().await?;
        Ok(compute.stop(name, by).await?)
    }

    pub async fn addresses(
        &self,
        cloud: ComputeCloud,
        name: &GroupName,
    ) -> Result<Vec<(u16, Option<std::net::IpAddr>)>, DeskError> {
        let group = self.group(cloud, name).await?;
        let addresses = self
            .desk(cloud)?
            .connected()?
            .private_addresses(&group)
            .await?;
        Ok(group
            .machines
            .iter()
            .map(|machine| machine.index)
            .zip(addresses)
            .collect())
    }

    pub async fn run(
        &self,
        place: &Place,
        command: &Command,
        by: &Initiator,
    ) -> Result<CommandEnd, DeskError> {
        let machine = self.machine(place).await?;
        let (_held, compute) = self.desk(place.cloud)?.changing().await?;
        Ok(compute.run(&machine, command, by).await?)
    }

    pub async fn start_job(
        &self,
        place: &Place,
        name: &JobName,
        script: &str,
        by: &Initiator,
    ) -> Result<(), DeskError> {
        let machine = self.machine(place).await?;
        let (_held, compute) = self.desk(place.cloud)?.changing().await?;
        compute.start_job(&machine, name, script, by).await?;
        Ok(())
    }

    pub async fn read_job(
        &self,
        place: &Place,
        name: &JobName,
        from: u64,
        most: usize,
    ) -> Result<JobRead, DeskError> {
        let job = self.job(place, name).await?;
        let compute = self.desk(place.cloud)?.connected()?;
        Ok(compute.read_job(&job, from, most).await?)
    }

    pub async fn stop_job(
        &self,
        place: &Place,
        name: &JobName,
        by: &Initiator,
    ) -> Result<(), DeskError> {
        let job = self.job(place, name).await?;
        let (_held, compute) = self.desk(place.cloud)?.changing().await?;
        Ok(compute.stop_job(&job, by).await?)
    }

    pub async fn run_sweep(&self) {
        loop {
            self.sweep().await;
            clock::sleep(SWEEP_EVERY).await;
        }
    }

    pub async fn sweep(&self) {
        for desk in &self.desks {
            let cloud = desk.account.cloud.as_str();
            if desk.account.ends_machines_itself {
                continue;
            }
            let compute = match desk.connected() {
                Ok(compute) => compute,
                Err(DeskError::NotConnected) => continue,
                Err(problem) => {
                    tracing::warn!(
                        cloud,
                        ?problem,
                        "machines whose time is up were not looked for"
                    );
                    continue;
                }
            };
            match compute.stop_expired(clock::wall_now()).await {
                Ok(ended) => {
                    for (group, stopped) in ended {
                        match stopped {
                            Ok(machines) => {
                                tracing::info!(cloud, %group, machines, "ended machines whose time is up");
                            }
                            Err(error) => {
                                tracing::error!(cloud, %group, %error, "machines whose time is up may still run");
                            }
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(cloud, %error, "machines whose time is up were not looked for");
                }
            }
        }
    }

    async fn machine(&self, place: &Place) -> Result<Machine, DeskError> {
        let group = self.group(place.cloud, &place.group).await?;
        let machine = group
            .machines
            .into_iter()
            .find(|machine| machine.index == place.machine);
        Ok(machine.ok_or(ComputeError::NotFound)?)
    }

    async fn job(&self, place: &Place, name: &JobName) -> Result<Job, DeskError> {
        Ok(Job {
            machine: self.machine(place).await?,
            name: name.clone(),
        })
    }

    async fn record(
        &self,
        cloud: ComputeCloud,
        action: AccountAction,
        by: &str,
    ) -> Result<(), DeskError> {
        let event = AccountEvent {
            cloud,
            action,
            by: by.to_owned(),
        };
        self.audit.record(event).await.map_err(unrecorded)
    }

    async fn record_after(&self, cloud: ComputeCloud, action: AccountAction, by: &str) {
        if let Err(error) = self.record(cloud, action, by).await {
            tracing::error!(
                cloud = cloud.as_str(),
                ?error,
                "a failed account change was not recorded"
            );
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place {
    pub cloud: ComputeCloud,
    pub group: GroupName,
    pub machine: u16,
}
