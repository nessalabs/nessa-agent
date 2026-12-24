use super::{
    seen::{power_of, seen_in, Seen},
    CloudBoxAction, CloudBoxAuditEvent, CloudBoxes, Placed, NESSA,
};
use crate::workspaces::domain::{
    AccountName, Cloud, CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState, OtherMachine,
    Power, RefusedFor,
};
use nessa_cloud_box_core::{whose, Claims, Phase, Saved, Whose};
use nessa_timer::clock;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};
use workspace_sdk::{
    domain::machines::{Inventory, Labels, MachineKey, MachineView, Removal},
    ports::IMachines,
};

#[derive(Default)]
pub(super) struct Listing {
    pub(super) account: Option<AccountName>,
    pub(super) fresh: bool,
    others: BTreeSet<String>,
    extras: BTreeMap<String, BTreeSet<String>>,
    unlabelled: BTreeSet<String>,
}

impl Listing {
    pub(super) fn others(&self, cloud: Cloud) -> impl Iterator<Item = OtherMachine> + '_ {
        self.others.iter().map(move |id| OtherMachine {
            cloud,
            id: id.clone(),
        })
    }

    pub(super) fn extras(&self, box_id: &CloudBoxId) -> Vec<String> {
        self.extras
            .get(box_id.as_str())
            .map_or_else(Vec::new, |ids| ids.iter().cloned().collect())
    }

    pub(super) fn lost_its_label(&self, box_id: &CloudBoxId) -> bool {
        self.unlabelled.contains(box_id.as_str())
    }
}

impl CloudBoxes {
    pub async fn sweep_from_time_to_time(self: Arc<Self>) {
        let mut in_a_row = 0u32;
        let mut after_a_removal: Option<clock::Instant> = None;
        loop {
            after_a_removal = after_a_removal.filter(|due| *due > clock::now());
            in_a_row = if self.sweep().await { 0 } else { in_a_row + 1 };
            let regular = clock::now() + self.next_sweep(in_a_row);
            loop {
                let due = after_a_removal.map_or(regular, |due| due.min(regular));
                tokio::select! {
                    () = clock::sleep_until(due) => break,
                    () = self.sweep_now.notified() => break,
                    () = self.sweep_soon.notified() => {
                        after_a_removal = Some(clock::now() + self.timing.after_removal);
                    }
                }
            }
        }
    }

    fn next_sweep(&self, in_a_row: u32) -> Duration {
        match in_a_row {
            0 => self.timing.between_sweeps,
            unsettled => self
                .timing
                .after_removal
                .saturating_mul(2u32.saturating_pow(unsettled.min(16) - 1))
                .min(self.timing.between_sweeps),
        }
    }

    pub async fn sweep(&self) -> bool {
        let mut whole = true;
        for cloud in self.backends.keys() {
            match self.sweep_cloud(*cloud).await {
                Ok(settled) => whole &= settled,
                Err(CloudBoxError::VaultLocked) => whole = false,
                Err(error) => {
                    tracing::warn!(cloud = cloud.as_str(), %error, "a cloud account's machines were not all looked at");
                    whole = false;
                }
            }
        }
        whole
    }

    async fn sweep_cloud(&self, cloud: Cloud) -> Result<bool, CloudBoxError> {
        let (backend, connection) = match self.load_connection(cloud).await {
            Ok(loaded) => loaded,
            Err(CloudBoxError::AccountDisconnected) => {
                self.listings().remove(&cloud);
                return Ok(true);
            }
            Err(error) => return Err(error),
        };
        let account = connection.account_name();
        self.not_fresh(cloud, &account);
        let made_from = backend.machines.new_box(&connection);
        let machines = backend
            .machines
            .machines(&connection, &made_from)
            .map_err(CloudBoxError::Machine)?;
        let mut settled = self.go_on_removing(cloud).await;
        let inventory = machines
            .list(&Labels::default())
            .await
            .map_err(CloudBoxError::Machine)?;
        let mut boxes = self.store.list()?;
        boxes.retain(|record| record.cloud == cloud && record.listed());
        let listing = Listing {
            account: Some(account.clone()),
            ..listed(&inventory, &boxes)
        };
        self.listings().insert(cloud, listing);
        for view in inventory.machines.iter().filter(|view| view.retired) {
            let swept = self.swept(cloud, view, machines.as_ref(), &boxes).await;
            settled &= match swept {
                Ok(gone) => gone,
                Err(error) => self.went(cloud, Err(error)),
            };
        }
        for record in &boxes {
            if record.account != account {
                let recognised = self.recognise(record, &account).await;
                settled &= self.went(cloud, recognised);
            } else if !agrees(record, &inventory)? {
                settled &= match self.look_at(record).await {
                    Ok(settled) => settled,
                    Err(error) => self.went(cloud, Err(error)),
                };
            }
        }
        Ok(settled)
    }

    fn went(&self, cloud: Cloud, step: Result<(), CloudBoxError>) -> bool {
        if let Err(error) = &step {
            tracing::warn!(cloud = cloud.as_str(), %error, "a machine of the account was not settled");
        }
        step.is_ok()
    }

    fn not_fresh(&self, cloud: Cloud, account: &AccountName) {
        let mut listings = self.listings();
        let listing = listings.entry(cloud).or_default();
        if listing.account.as_ref() != Some(account) {
            *listing = Listing {
                account: Some(account.clone()),
                ..Listing::default()
            };
        }
        listing.fresh = false;
    }

    async fn recognise(
        &self,
        record: &CloudBoxRecord,
        account: &AccountName,
    ) -> Result<(), CloudBoxError> {
        if !account.could_be(&record.account) {
            return Ok(());
        }
        let lock = self.box_lock(&record.box_id).await;
        let _held = lock.lock().await;
        let Some(record) = self.store.read(&record.box_id)? else {
            return Ok(());
        };
        match self.placed(record).await {
            Ok(_) | Err(CloudBoxError::OnAnotherAccount) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub(super) fn mark_unlabelled(&self, record: &CloudBoxRecord) {
        self.listings()
            .entry(record.cloud)
            .or_insert_with(|| Listing {
                account: Some(record.account.clone()),
                ..Listing::default()
            })
            .unlabelled
            .insert(record.box_id.as_str().to_owned());
    }

    async fn go_on_removing(&self, cloud: Cloud) -> bool {
        let records = match self.store.list() {
            Ok(records) => records,
            Err(error) => return self.went(cloud, Err(error)),
        };
        let mut settled = true;
        for record in records {
            if record.cloud != cloud || record.state() != CloudBoxState::Removing {
                continue;
            }
            let lock = self.box_lock(&record.box_id).await;
            let _held = lock.lock().await;
            settled &= match self.go_on_removing_one(&record.box_id).await {
                Ok(settled) => settled,
                Err(error) => self.went(cloud, Err(error)),
            };
        }
        settled
    }

    async fn go_on_removing_one(&self, box_id: &CloudBoxId) -> Result<bool, CloudBoxError> {
        let Some(record) = self.store.read(box_id)? else {
            return Ok(true);
        };
        match self.placed(record).await {
            Ok(placed) => {
                let left = self.removed(placed, NESSA).await?;
                Ok(left.state() != CloudBoxState::Removing)
            }
            Err(CloudBoxError::OnAnotherAccount) => Ok(true),
            Err(error) => Err(error),
        }
    }

    async fn swept(
        &self,
        cloud: Cloud,
        view: &MachineView,
        machines: &dyn IMachines,
        boxes: &[CloudBoxRecord],
    ) -> Result<bool, CloudBoxError> {
        let held = match named(boxes, view.machine.key()) {
            Some(record) => Some(self.box_lock(&record.box_id).await.lock_owned().await),
            None => None,
        };
        let told = |action, cause: String| CloudBoxAuditEvent {
            box_id: named(boxes, view.machine.key()).map(|record| record.box_id.clone()),
            cloud,
            key: Some(view.machine.key().as_str().to_owned()),
            machine: view.machine.id().map(str::to_owned),
            before: None,
            after: None,
            action,
            cause,
            failure: None,
            initiator: NESSA.to_owned(),
        };
        self.record(told(CloudBoxAction::SweepRequested, "key_given_up".into()))?;
        let answer = machines.remove(&view.machine).await;
        drop(held);
        match answer {
            Ok(removal) => {
                let action = match removal {
                    Removal::Removed => CloudBoxAction::Swept,
                    Removal::NotFound => CloudBoxAction::SweepFoundNothing,
                    Removal::Pending => CloudBoxAction::SweepPending,
                    Removal::Unkeyed => CloudBoxAction::SweepLostItsLabel,
                };
                self.record(told(action, "cloud_answered".into()))?;
                Ok(matches!(removal, Removal::Removed | Removal::NotFound))
            }
            Err(error) => {
                let cause = error.to_string();
                let error = CloudBoxError::Machine(error);
                self.record(CloudBoxAuditEvent {
                    failure: Some(error.word()),
                    ..told(CloudBoxAction::SweepFailed, cause)
                })?;
                Err(error)
            }
        }
    }

    async fn look_at(&self, record: &CloudBoxRecord) -> Result<bool, CloudBoxError> {
        let lock = self.box_lock(&record.box_id).await;
        let _held = lock.lock().await;
        let Some(record) = self.store.read(&record.box_id)? else {
            return Ok(true);
        };
        if !has_a_place(&record) {
            return Ok(true);
        }
        let placed = match self.placed(record).await {
            Ok(placed) => placed,
            Err(CloudBoxError::OnAnotherAccount) => return Ok(true),
            Err(error) => return Err(error),
        };
        let seen = self.seen(&placed).await?;
        if placed.record.refused_for().is_some() {
            return self.look_at_refused(&placed, seen).await;
        }
        let Seen::Own(state) = seen else {
            return Ok(true);
        };
        let record = &placed.record;
        let (power, action) = match (record.power, power_of(state)) {
            (kept, seen) if kept == seen => return Ok(true),
            (_, Power::Stopping) | (Power::Stopping, Power::MayRun) => return Ok(false),
            (_, Power::Rests) if self.may_still_start(record) => return Ok(false),
            (_, Power::Rests) => (Power::Rests, CloudBoxAction::FoundAtRest),
            (_, Power::MayRun) => (Power::MayRun, CloudBoxAction::FoundRunning),
        };
        self.powered(record, power, action, "listed", NESSA)?;
        Ok(true)
    }

    async fn look_at_refused(
        &self,
        placed: &Placed<'_>,
        seen: Seen,
    ) -> Result<bool, CloudBoxError> {
        let record = &placed.record;
        let after = match seen {
            Seen::GivenUp => return Ok(true),
            Seen::Own(state) => record.seen_again(power_of(state))?,
            Seen::Another => record.refused(RefusedFor::AnotherMachine)?,
            Seen::LostItsLabel => record.refused(RefusedFor::LostItsLabel)?,
            Seen::Nothing => record.refused(RefusedFor::Gone)?,
        };
        if after.refused_for() == Some(RefusedFor::NotAsAgreed) && after.power == Power::MayRun {
            self.stop_refused(placed).await;
        }
        if after != *record {
            self.change(record, after, CloudBoxAction::RefusedSeen, "listed", NESSA)?;
        }
        Ok(true)
    }
}

fn has_a_place(record: &CloudBoxRecord) -> bool {
    matches!(
        record.life.phase(),
        Phase::SettingUp(_) | Phase::Ready(_) | Phase::Refused(..)
    )
}

fn agrees(record: &CloudBoxRecord, inventory: &Inventory) -> Result<bool, CloudBoxError> {
    if !has_a_place(record) {
        return Ok(true);
    }
    if record.refused_for().is_some() {
        return Ok(false);
    }
    Ok(match seen_in(record, inventory)? {
        Seen::Own(state) => power_of(state) == record.power,
        _ => true,
    })
}

fn listed(inventory: &Inventory, boxes: &[CloudBoxRecord]) -> Listing {
    let mut listing = Listing {
        fresh: true,
        ..Listing::default()
    };
    for view in &inventory.machines {
        let Some(id) = view.machine.id() else {
            continue;
        };
        let named = named(boxes, view.machine.key());
        match whose(claims(view.retired, named, id, boxes)) {
            Whose::ExtraOfABox => {
                if let Some(record) = named {
                    listing
                        .extras
                        .entry(record.box_id.as_str().to_owned())
                        .or_default()
                        .insert(id.to_owned());
                }
            }
            Whose::Unknown => {
                listing.others.insert(id.to_owned());
            }
            Whose::Boxs => {
                let lost = boxes
                    .iter()
                    .filter(|record| has_id(record, id))
                    .filter(|record| record.key().ok().as_ref() != Some(view.machine.key()));
                listing
                    .unlabelled
                    .extend(lost.map(|record| record.box_id.as_str().to_owned()));
            }
            Whose::NobodysAnyMore => {}
        }
    }
    for id in &inventory.unkeyed {
        match boxes.iter().find(|record| has_id(record, id)) {
            Some(record) => {
                listing.unlabelled.insert(record.box_id.as_str().to_owned());
            }
            None => {
                listing.others.insert(id.clone());
            }
        }
    }
    listing
}

fn named<'a>(boxes: &'a [CloudBoxRecord], key: &MachineKey) -> Option<&'a CloudBoxRecord> {
    boxes
        .iter()
        .find(|record| record.key().ok().as_ref() == Some(key))
}

fn has_id(record: &CloudBoxRecord, id: &str) -> bool {
    record
        .life
        .machine()
        .is_some_and(|machine| machine.id == id)
}

fn claims(
    key_given_up: bool,
    named: Option<&CloudBoxRecord>,
    id: &str,
    boxes: &[CloudBoxRecord],
) -> Claims {
    Claims {
        key_given_up,
        box_with_its_key: named.map(|record| match record.life.machine() {
            None => Saved::NoMachineYet,
            Some(machine) if machine.id == id => Saved::ThisMachine,
            Some(_) => Saved::AnotherMachine,
        }),
        box_with_its_id: boxes.iter().any(|record| has_id(record, id)),
    }
}
