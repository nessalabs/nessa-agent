//! Cloud Boxes: gateways on machines of the person's own cloud account.
//!
//! ```text
//! bring_up  a key is saved, the machine asked for, its answer saved, then used
//! sleep     the gateway is drained before its machine is stopped
//! remove    the box says so before its key is given up
//! sweep     an account's machines are listed, those given up are removed
//! ```
//!
//! The states are in docs/state/services/gateway/cloud-box-machine.md and
//! cloud-box-sleep.md. One operation on a box runs at a time, under its lock.
mod bring_up;
mod ports;
mod remove;
mod sleep;
mod sweep;
mod telling;

pub use ports::{
    BoxFuture, BoxHomes, BoxSetup, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxBackend,
    CloudBoxStore, GatewayProbe, SetUp,
};

use super::BoxCloud;
use crate::workspaces::domain::{
    AccountName, Cloud, CloudBoxError, CloudBoxId, CloudBoxList, CloudBoxName, CloudBoxRecord,
    CloudBoxSummary, CloudBoxUrl, CloudConnection, Failure, Power,
};
use nessa_timer::clock;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex as StdMutex, OnceLock, PoisonError, Weak},
    time::{Duration, UNIX_EPOCH},
};
use sweep::Listing;
use tokio::sync::{Mutex, Notify, OwnedMutexGuard};
use workspace_sdk::{
    domain::machines::{Labels, Lifetime, MachineError, MachineRequest},
    ports::IMachines,
};

pub const ENSURED_BOX_NAME: &str = "Cloud box";
const NESSA: &str = "nessa";
const BOX_LABEL: &str = "nessa_box";

#[derive(Clone, Copy, Debug)]
pub struct BoxTiming {
    pub stop_deadline: Duration,
    pub settle_poll: Duration,
    pub ask_again: Duration,
    pub after_removal: Duration,
    pub between_sweeps: Duration,
}

impl Default for BoxTiming {
    fn default() -> Self {
        Self {
            stop_deadline: Duration::from_secs(180),
            settle_poll: Duration::from_secs(2),
            ask_again: Duration::from_secs(3),
            after_removal: Duration::from_secs(120),
            between_sweeps: Duration::from_secs(30 * 60),
        }
    }
}

pub struct CloudBoxes {
    backends: HashMap<Cloud, CloudBoxBackend>,
    store: Arc<dyn CloudBoxStore>,
    setup: Arc<dyn BoxSetup>,
    probe: Arc<dyn GatewayProbe>,
    audit: Arc<dyn CloudBoxAudit>,
    timing: BoxTiming,
    locks: Mutex<HashMap<String, Weak<Mutex<()>>>>,
    homes: OnceLock<Arc<dyn BoxHomes>>,
    home_lock: Arc<Mutex<()>>,
    listings: StdMutex<HashMap<Cloud, Listing>>,
    sweep_soon: Notify,
    sweep_now: Notify,
}

struct Placed<'a> {
    backend: &'a CloudBoxBackend,
    connection: CloudConnection,
    machines: Arc<dyn IMachines>,
    record: CloudBoxRecord,
}

impl CloudBoxes {
    pub fn new(
        backends: Vec<CloudBoxBackend>,
        store: Arc<dyn CloudBoxStore>,
        setup: Arc<dyn BoxSetup>,
        probe: Arc<dyn GatewayProbe>,
        audit: Arc<dyn CloudBoxAudit>,
    ) -> Self {
        Self {
            backends: backends
                .into_iter()
                .map(|each| (each.cloud, each))
                .collect(),
            store,
            setup,
            probe,
            audit,
            timing: BoxTiming::default(),
            locks: Mutex::default(),
            homes: OnceLock::new(),
            home_lock: Arc::default(),
            listings: StdMutex::default(),
            sweep_soon: Notify::new(),
            sweep_now: Notify::new(),
        }
    }

    pub fn with_timing(mut self, timing: BoxTiming) -> Self {
        self.timing = timing;
        self
    }

    pub fn bind_homes(&self, homes: Arc<dyn BoxHomes>) {
        let _ = self.homes.set(homes);
    }

    pub async fn hold_for_home(
        &self,
        box_id: &CloudBoxId,
    ) -> Result<Option<OwnedMutexGuard<()>>, CloudBoxError> {
        let guard = self.home_lock.clone().lock_owned().await;
        let stays = self
            .store
            .read(box_id)?
            .is_some_and(|record| record.stays());
        Ok(stays.then_some(guard))
    }

    pub async fn list(&self) -> Result<CloudBoxList, CloudBoxError> {
        let mut accounts: BTreeMap<&str, Option<AccountName>> = BTreeMap::new();
        let mut offered = Vec::new();
        for (cloud, backend) in &self.backends {
            match self.load_connection(*cloud).await {
                Ok((_, connection)) => {
                    accounts.insert(cloud.as_str(), Some(connection.account_name()));
                    if offers(backend.machines.as_ref(), &connection) {
                        offered.push(*cloud);
                    }
                }
                Err(CloudBoxError::AccountDisconnected) => {
                    accounts.insert(cloud.as_str(), None);
                }
                Err(_) => {}
            }
        }
        offered.sort_by_key(|cloud| cloud.as_str());
        let mut records = self.store.list()?;
        records.retain(CloudBoxRecord::listed);
        records.sort_by_key(|record| record.created_at_ms);
        let listings = self.listings();
        let of_this_account = |cloud: &Cloud| {
            listings
                .get(cloud)
                .filter(|listing| accounts.get(cloud.as_str()) == Some(&listing.account))
        };
        let boxes = records
            .iter()
            .map(|record| CloudBoxSummary {
                on_another_account: accounts
                    .get(record.cloud.as_str())
                    .is_some_and(|account| account.as_ref() != Some(&record.account)),
                ..summary(record, of_this_account(&record.cloud))
            })
            .collect();
        let mut others: Vec<_> = self
            .backends
            .keys()
            .filter_map(|cloud| of_this_account(cloud).map(|listing| listing.others(*cloud)))
            .flatten()
            .collect();
        others.sort_by(|a, b| (a.cloud.as_str(), &a.id).cmp(&(b.cloud.as_str(), &b.id)));
        let mut unread: Vec<_> = accounts
            .iter()
            .filter(|(_, account)| account.is_some())
            .filter_map(|(cloud, _)| Cloud::parse(cloud))
            .filter(|cloud| of_this_account(cloud).is_none_or(|listing| !listing.fresh))
            .collect();
        if unread.iter().any(|cloud| of_this_account(cloud).is_none()) {
            self.sweep_now.notify_one();
        }
        unread.sort_by_key(|cloud| cloud.as_str());
        Ok(CloudBoxList {
            boxes,
            others,
            unread,
            offered,
        })
    }

    pub async fn rename(
        &self,
        box_id: &CloudBoxId,
        name: CloudBoxName,
        who: &str,
    ) -> Result<CloudBoxSummary, CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let record = self.known(box_id)?;
        if !record.stays() {
            return Err(CloudBoxError::BeingRemoved);
        }
        let cause = format!("from={:?}; to={:?}", record.name.as_str(), name.as_str());
        let renamed = CloudBoxRecord {
            name,
            ..record.clone()
        };
        let renamed = self.change(&record, renamed, "renamed", &cause, who)?;
        Ok(self.summary(&renamed))
    }

    fn known(&self, box_id: &CloudBoxId) -> Result<CloudBoxRecord, CloudBoxError> {
        self.store
            .read(box_id)?
            .filter(CloudBoxRecord::listed)
            .ok_or(CloudBoxError::NotFound)
    }

    fn listings(&self) -> std::sync::MutexGuard<'_, HashMap<Cloud, Listing>> {
        self.listings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn summary(&self, record: &CloudBoxRecord) -> CloudBoxSummary {
        summary(record, self.listings().get(&record.cloud))
    }

    async fn box_lock(&self, box_id: &CloudBoxId) -> Arc<Mutex<()>> {
        self.keyed_lock(box_id.as_str()).await
    }

    async fn keyed_lock(&self, key: &str) -> Arc<Mutex<()>> {
        let mut map = self.locks.lock().await;
        map.retain(|_, weak| weak.strong_count() > 0);
        if let Some(existing) = map.get(key).and_then(Weak::upgrade) {
            return existing;
        }
        let lock = Arc::new(Mutex::new(()));
        map.insert(key.to_owned(), Arc::downgrade(&lock));
        lock
    }

    async fn load_connection(
        &self,
        cloud: Cloud,
    ) -> Result<(&CloudBoxBackend, CloudConnection), CloudBoxError> {
        let backend = self
            .backends
            .get(&cloud)
            .ok_or(CloudBoxError::AccountDisconnected)?;
        let connection = backend.settings.read().await.map_err(|error| match error {
            Failure::Locked => CloudBoxError::VaultLocked,
            Failure::NotConfigured => CloudBoxError::AccountDisconnected,
            _ => CloudBoxError::Machine(MachineError::Provider),
        })?;
        Ok((backend, connection))
    }

    async fn placed(&self, record: CloudBoxRecord) -> Result<Placed<'_>, CloudBoxError> {
        let (backend, connection) = self.load_connection(record.cloud).await?;
        let machines = backend
            .machines
            .machines(&connection, &record.made_from)
            .map_err(CloudBoxError::Machine)?;
        let account = connection.account_name();
        let record = if account == record.account {
            record
        } else {
            self.recognised(record, account, machines.as_ref()).await?
        };
        Ok(Placed {
            backend,
            connection,
            machines,
            record,
        })
    }

    async fn recognised(
        &self,
        record: CloudBoxRecord,
        account: AccountName,
        machines: &dyn IMachines,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        if !account.could_be(&record.account) {
            return Err(CloudBoxError::OnAnotherAccount);
        }
        match machines.state(&record.machine()?).await {
            Ok(Some(_)) | Err(MachineError::Ambiguous) => {}
            Ok(None) => return Err(CloudBoxError::OnAnotherAccount),
            Err(error) => return Err(CloudBoxError::Machine(error)),
        }
        let cause = format!("from={}; to={}", record.account.as_str(), account.as_str());
        let moved = CloudBoxRecord {
            account,
            ..record.clone()
        };
        self.change(&record, moved, "account_recognised", &cause, NESSA)
    }

    async fn address(&self, placed: &Placed<'_>, id: &str, tunnel: CloudBoxUrl) -> CloudBoxUrl {
        let Some(port) = self.setup.port() else {
            tracing::error!("the box's gateway.env names no port; using the box's tunnel");
            return tunnel;
        };
        let published = placed
            .backend
            .machines
            .publish(&placed.connection, id, port)
            .await;
        let url = match published {
            Ok(None) => return tunnel,
            Ok(Some(origin)) => CloudBoxUrl::new(origin.websocket_url()),
            Err(error) => {
                tracing::warn!(id, %error, "the cloud did not serve the box's gateway; using its tunnel");
                return tunnel;
            }
        };
        match url {
            Ok(url) if self.probe.opens(&url).await => url,
            _ => {
                tracing::warn!(
                    id,
                    "the box's gateway did not open at the cloud's address; using its tunnel"
                );
                tunnel
            }
        }
    }

    fn change(
        &self,
        before: &CloudBoxRecord,
        after: CloudBoxRecord,
        action: &'static str,
        cause: &str,
        who: &str,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        let after = self.save(before, after, action, who)?;
        self.record(event(Some(before), &after, action, cause.to_owned(), who))?;
        Ok(after)
    }

    fn save(
        &self,
        before: &CloudBoxRecord,
        after: CloudBoxRecord,
        action: &'static str,
        who: &str,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        let after = CloudBoxRecord {
            updated_at_ms: now_ms(),
            ..after
        };
        match self.store.save(&after) {
            Ok(()) => Ok(after),
            Err(error) => Err(self.failed(
                before,
                "not_saved",
                format!("{action}: {error}"),
                error,
                who,
            )),
        }
    }

    fn look_again(&self) {
        self.sweep_soon.notify_one();
    }

    fn record(&self, event: CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        self.audit
            .record(&event)
            .map_err(|audit| CloudBoxError::AuditDeliveryFailed {
                operation: None,
                audit: audit.to_string(),
            })?;
        telling::tell(&event);
        Ok(())
    }

    fn failed(
        &self,
        record: &CloudBoxRecord,
        action: &'static str,
        cause: String,
        error: CloudBoxError,
        who: &str,
    ) -> CloudBoxError {
        let event = CloudBoxAuditEvent {
            failure: Some(error.word()),
            ..event(Some(record), record, action, cause, who)
        };
        match self.record(event) {
            Err(CloudBoxError::AuditDeliveryFailed { audit, .. }) => {
                CloudBoxError::AuditDeliveryFailed {
                    operation: Some(Box::new(error)),
                    audit,
                }
            }
            _ => error,
        }
    }
}

fn event(
    before: Option<&CloudBoxRecord>,
    after: &CloudBoxRecord,
    action: &'static str,
    cause: String,
    who: &str,
) -> CloudBoxAuditEvent {
    CloudBoxAuditEvent {
        box_id: Some(after.box_id.clone()),
        cloud: after.cloud,
        key: after.key().ok().map(|key| key.as_str().to_owned()),
        machine: after.life.machine().map(|machine| machine.id.clone()),
        before: before.map(CloudBoxRecord::state),
        after: Some(after.state()),
        action,
        cause,
        failure: None,
        initiator: who.to_owned(),
    }
}

fn summary(record: &CloudBoxRecord, listing: Option<&Listing>) -> CloudBoxSummary {
    let state = record.state();
    CloudBoxSummary {
        box_id: record.box_id.clone(),
        name: record.name.clone(),
        cloud: record.cloud,
        machine: record.life.machine().map(|machine| machine.id.clone()),
        url: record.url.clone(),
        state,
        may_run: record.power != Power::Rests && record.may_have_a_machine(),
        refused_for: record.refused_for,
        extra_machines: listing.map_or_else(Vec::new, |listing| listing.extras(&record.box_id)),
        lost_its_label: listing.is_some_and(|listing| listing.lost_its_label(&record.box_id)),
        on_another_account: false,
        created_at_ms: record.created_at_ms,
        updated_at_ms: record.updated_at_ms,
    }
}

fn request(record: &CloudBoxRecord) -> Result<MachineRequest, CloudBoxError> {
    let labels = BTreeMap::from([(BOX_LABEL.to_owned(), record.box_id.as_str().to_owned())]);
    Labels::new(labels)
        .and_then(|labels| {
            MachineRequest::builder(&record.made_from.template, Lifetime::Unlimited)
                .labels(labels)
                .build()
        })
        .map_err(CloudBoxError::Machine)
}

fn offers(cloud: &dyn BoxCloud, connection: &CloudConnection) -> bool {
    let made_from = cloud.new_box(connection);
    let asked = MachineRequest::builder(&made_from.template, Lifetime::Unlimited).build();
    match (cloud.machines(connection, &made_from), asked) {
        (Ok(machines), Ok(asked)) => meets(machines.as_ref(), &asked).is_ok(),
        _ => false,
    }
}

fn meets(machines: &dyn IMachines, asked: &MachineRequest) -> Result<(), MachineError> {
    let limits = machines.limits();
    if !limits.connections {
        return Err(MachineError::NotOffered(
            workspace_sdk::domain::machines::Need::Connections,
        ));
    }
    limits.meet(asked)
}

fn now_ms() -> u64 {
    clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}
