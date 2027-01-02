use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use nessa_compute::{
    application::Compute,
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, Group, GroupName, GroupRequest, Job,
        JobName, JobRead, Machine, Offer, PriceList, Refusal, LARGEST_GROUP,
    },
};
use nessa_telemetry::Run;
use nessa_timer::{again::contained, clock};
use tokio::sync::{Notify, RwLock, RwLockReadGuard};
use zeroize::Zeroizing;

pub use nessa_compute::application::Initiator;

use nessa_vault::application::{SecretStore, SecretUnavailable};

pub const SWEEP_EVERY: Duration = Duration::from_secs(60);

pub struct OfferedKey {
    pub id: Option<Zeroizing<String>>,
    pub key: Zeroizing<String>,
}

#[async_trait]
pub trait AccountMaker: Send + Sync {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError>;
}

#[async_trait]
pub trait SignIn: Send + Sync {
    async fn held(&self) -> Result<bool, SecretUnavailable>;
}

#[async_trait]
pub trait Prices: Send + Sync {
    async fn read(&self) -> Option<PriceList>;
}

pub struct NoPrices;

#[async_trait]
impl Prices for NoPrices {
    async fn read(&self) -> Option<PriceList> {
        None
    }
}

#[derive(Clone)]
pub enum AccountKey {
    Saved {
        entry: Arc<dyn SecretStore>,
        maker: Arc<dyn AccountMaker>,
    },
    SignedIn(Arc<dyn SignIn>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AccountAction {
    ConnectAsked,
    Connected,
    ConnectFailed(String),
    DisconnectAsked { machines_known: bool },
    Disconnected,
    DisconnectFailed(String),
    SweepFailed(String),
    SweepWorksAgain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountEvent {
    pub cloud: ComputeCloud,
    pub action: AccountAction,
    pub by: Initiator,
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

pub async fn on_entry<T: Send + 'static>(
    entry: &Arc<dyn SecretStore>,
    act: impl FnOnce(&dyn SecretStore) -> Result<T, SecretUnavailable> + Send + 'static,
) -> Result<T, SecretUnavailable> {
    let entry = entry.clone();
    nessa_telemetry::blocking(move || act(entry.as_ref()))
        .await
        .unwrap_or(Err(SecretUnavailable::Unavailable))
}

async fn forget(entry: &Arc<dyn SecretStore>) -> Result<(), SecretUnavailable> {
    on_entry(entry, |entry| entry.delete()).await
}

async fn sweep_problem(compute: &Compute) -> Option<String> {
    let ended = match compute.stop_expired(clock::wall_now()).await {
        Ok(ended) => ended,
        Err(error) => return Some(error.to_string()),
    };
    let failed: Vec<String> = ended
        .into_iter()
        .filter_map(|(group, stopped)| Some(format!("{group}: {}", stopped.err()?)))
        .collect();
    (!failed.is_empty()).then(|| failed.join("; "))
}

fn unrecorded(audit: String) -> DeskError {
    ComputeError::AuditFailed { cause: None, audit }.into()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountStatus {
    pub cloud: ComputeCloud,
    pub connected: bool,
    pub ends_machines_itself: bool,
    pub sweep_problem: Option<String>,
}

pub struct ComputeAccount {
    pub cloud: ComputeCloud,
    pub ends_machines_itself: bool,
    pub compute: Compute,
    pub key: AccountKey,
}

struct Desk {
    account: ComputeAccount,
    door: RwLock<()>,
    sweep_problem: Mutex<Option<String>>,
}

type OwnKey<'a> = (&'a Arc<dyn SecretStore>, &'a Arc<dyn AccountMaker>);

impl Desk {
    async fn saved(&self) -> Result<bool, DeskError> {
        Ok(match &self.account.key {
            AccountKey::Saved { entry, .. } => {
                on_entry(entry, |entry| entry.read()).await?.is_some()
            }
            AccountKey::SignedIn(sign_in) => sign_in.held().await?,
        })
    }

    fn own_key(&self) -> Result<OwnKey<'_>, DeskError> {
        match &self.account.key {
            AccountKey::Saved { entry, maker } => Ok((entry, maker)),
            AccountKey::SignedIn(_) => Err(ComputeError::from(Refusal::Rejected(
                "this account is signed in and out under cloud boxes".to_owned(),
            ))
            .into()),
        }
    }

    async fn connected(&self) -> Result<&Compute, DeskError> {
        if self.saved().await? {
            Ok(&self.account.compute)
        } else {
            Err(DeskError::NotConnected)
        }
    }

    fn sweep_problem(&self) -> Option<String> {
        self.sweep_problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_sweep_problem(&self, problem: Option<String>) {
        *self
            .sweep_problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = problem;
    }

    async fn changing(&self) -> Result<(RwLockReadGuard<'_, ()>, &Compute), DeskError> {
        let held = self.door.read().await;
        Ok((held, self.connected().await?))
    }
}

pub struct ComputeDesk {
    desks: Vec<Desk>,
    connected: Notify,
    audit: Arc<dyn AccountAudit>,
    prices: Arc<dyn Prices>,
}

impl ComputeDesk {
    pub fn new(accounts: Vec<ComputeAccount>, audit: Arc<dyn AccountAudit>) -> Self {
        let desk = |account| Desk {
            account,
            door: RwLock::new(()),
            sweep_problem: Mutex::default(),
        };
        Self {
            desks: accounts.into_iter().map(desk).collect(),
            connected: Notify::new(),
            audit,
            prices: Arc::new(NoPrices),
        }
    }

    pub fn with_prices(mut self, prices: Arc<dyn Prices>) -> Self {
        self.prices = prices;
        self
    }

    pub async fn prices(&self) -> Option<PriceList> {
        self.prices.read().await
    }

    fn desk(&self, cloud: ComputeCloud) -> Result<&Desk, DeskError> {
        self.desks
            .iter()
            .find(|desk| desk.account.cloud == cloud)
            .ok_or(DeskError::NotConfigured)
    }

    pub async fn accounts(&self) -> Result<Vec<AccountStatus>, DeskError> {
        let mut accounts = Vec::with_capacity(self.desks.len());
        for desk in &self.desks {
            accounts.push(AccountStatus {
                cloud: desk.account.cloud,
                connected: desk.saved().await?,
                ends_machines_itself: desk.account.ends_machines_itself,
                sweep_problem: desk.sweep_problem(),
            });
        }
        Ok(accounts)
    }

    pub async fn connect(
        &self,
        cloud: ComputeCloud,
        offered: OfferedKey,
        by: &str,
    ) -> Result<(), DeskError> {
        let by = Initiator::Person(by.to_owned());
        let desk = self.desk(cloud)?;
        let (entry, maker) = desk.own_key()?;
        let _held = desk.door.try_write().map_err(|_| DeskError::InUse)?;
        if desk.saved().await? {
            return Err(DeskError::AlreadyConnected);
        }
        self.record(cloud, AccountAction::ConnectAsked, &by).await?;
        let kept = match maker.make(offered).await {
            Ok(made) => self.keep(cloud, entry, made, &by).await,
            Err(error) => Err(error.into()),
        };
        if let Err(error) = kept {
            let failed = AccountAction::ConnectFailed(format!("{error:?}"));
            self.record_after(cloud, failed, &by).await;
            return Err(error);
        }
        self.connected.notify_one();
        Ok(())
    }

    async fn keep(
        &self,
        cloud: ComputeCloud,
        entry: &Arc<dyn SecretStore>,
        made: Zeroizing<Vec<u8>>,
        by: &Initiator,
    ) -> Result<(), DeskError> {
        let written = on_entry(entry, move |entry| entry.write(&made)).await;
        let kept = match written {
            Ok(()) => self.record(cloud, AccountAction::Connected, by).await,
            Err(problem) => Err(problem.into()),
        };
        match kept {
            Err(DeskError::VaultLocked) => kept,
            Err(_) if forget(entry).await.is_err() => Err(DeskError::StorageUnavailable),
            kept => kept,
        }
    }

    pub async fn disconnect(
        &self,
        cloud: ComputeCloud,
        leave_machines: bool,
        by: &str,
    ) -> Result<(), DeskError> {
        let by = Initiator::Person(by.to_owned());
        let desk = self.desk(cloud)?;
        let (entry, _) = desk.own_key()?;
        let _held = desk.door.try_write().map_err(|_| DeskError::InUse)?;
        let compute = match desk.connected().await {
            Err(DeskError::NotConnected) => return Ok(()),
            found => found?,
        };
        let machines_known = match compute.groups().await {
            Ok(groups) if groups.is_empty() => true,
            Ok(_) => return Err(DeskError::InUse),
            Err(ComputeError::Refused(Refusal::KeyRefused | Refusal::Account(_)))
                if leave_machines =>
            {
                false
            }
            Err(error) => return Err(error.into()),
        };
        self.record(
            cloud,
            AccountAction::DisconnectAsked { machines_known },
            &by,
        )
        .await?;
        if let Err(problem) = forget(entry).await {
            let failed = AccountAction::DisconnectFailed(format!("{problem:?}"));
            self.record_after(cloud, failed, &by).await;
            return Err(problem.into());
        }
        desk.set_sweep_problem(None);
        self.record(cloud, AccountAction::Disconnected, &by).await
    }

    pub async fn offers(&self, cloud: ComputeCloud) -> Result<Vec<Offer>, DeskError> {
        Ok(self.desk(cloud)?.connected().await?.offers().await?)
    }

    pub async fn groups(&self, cloud: ComputeCloud) -> Result<Vec<Group>, DeskError> {
        Ok(self.desk(cloud)?.connected().await?.groups().await?)
    }

    pub async fn group(&self, cloud: ComputeCloud, name: &GroupName) -> Result<Group, DeskError> {
        let found = self.desk(cloud)?.connected().await?.group(name).await?;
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
        let mut group = self.group(cloud, name).await?;
        group
            .machines
            .retain(|machine| machine.index < LARGEST_GROUP);
        let addresses = self
            .desk(cloud)?
            .connected()
            .await?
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
        let compute = self.desk(place.cloud)?.connected().await?;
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

    #[cfg(test)]
    pub fn last_sweep_problem(&self, cloud: ComputeCloud) -> Option<String> {
        self.desk(cloud).ok()?.sweep_problem()
    }

    pub async fn run_sweep(&self) {
        loop {
            Run::of_work("machines").carry(self.sweep()).await;
            tokio::select! {
                () = clock::sleep(SWEEP_EVERY) => {}
                () = self.connected.notified() => {}
            }
        }
    }

    pub async fn sweep(&self) {
        for desk in &self.desks {
            if desk.account.ends_machines_itself {
                continue;
            }
            if let Err(reason) = contained(self.sweep_desk(desk)).await {
                self.swept(desk, Some(format!("the sweep crashed: {reason}")))
                    .await;
            }
        }
    }

    async fn sweep_desk(&self, desk: &Desk) {
        let problem = match desk.connected().await {
            Ok(compute) => sweep_problem(compute).await,
            Err(DeskError::NotConnected) => None,
            Err(DeskError::VaultLocked) => return,
            Err(problem) => Some(format!("{problem:?}")),
        };
        if problem.is_some() && desk.saved().await == Ok(false) {
            return;
        }
        self.swept(desk, problem).await;
    }

    async fn swept(&self, desk: &Desk, problem: Option<String>) {
        let before = desk.sweep_problem();
        if before == problem {
            return;
        }
        let action = match &problem {
            Some(problem) => AccountAction::SweepFailed(problem.clone()),
            None => AccountAction::SweepWorksAgain,
        };
        self.record_after(desk.account.cloud, action, &Initiator::Nessa)
            .await;
        desk.set_sweep_problem(problem);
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
        by: &Initiator,
    ) -> Result<(), DeskError> {
        let event = AccountEvent {
            cloud,
            action,
            by: by.clone(),
        };
        self.audit.record(event).await.map_err(unrecorded)
    }

    async fn record_after(&self, cloud: ComputeCloud, action: AccountAction, by: &Initiator) {
        if let Err(error) = self.record(cloud, action, by).await {
            tracing::error!(
                cloud = cloud.as_str(),
                ?error,
                "a problem with an account was not recorded"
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
