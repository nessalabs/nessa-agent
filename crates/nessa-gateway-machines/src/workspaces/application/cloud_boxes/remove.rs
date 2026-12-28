use super::{CloudBoxAction, CloudBoxes, Placed, NESSA};
use crate::workspaces::domain::{
    BoxMachine, CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState,
};
use nessa_cloud_box_core::{Answer, Event, Gone, Phase};
use workspace_sdk::domain::machines::{MachineError, Removal};

const ROUNDS: u32 = 3;

impl CloudBoxes {
    pub async fn delete(&self, box_id: &CloudBoxId, who: &str) -> Result<bool, CloudBoxError> {
        self.delete_for(box_id, "person_asked", who).await
    }

    pub async fn delete_for(
        &self,
        box_id: &CloudBoxId,
        cause: &str,
        who: &str,
    ) -> Result<bool, CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let Some(record) = self.store.read(box_id)? else {
            return Err(CloudBoxError::NotFound);
        };
        if !record.listed() {
            return Ok(true);
        }
        if record.stays() {
            self.not_a_home(&record, who).await?;
        }
        let placed = match self.placed(record.clone()).await {
            Ok(placed) => placed,
            Err(error) => {
                let cause = error.to_string();
                return Err(self.failed(&record, CloudBoxAction::RemoveRefused, cause, error, who));
            }
        };
        let placed = if placed.record.stays() {
            let mut placed = placed;
            let _home = self.home_lock.lock().await;
            self.not_a_home(&placed.record, who).await?;
            let life = placed.record.life.after(Event::PersonRemoves)?;
            placed.record = self.given_up(&placed.record, life, cause, who)?;
            placed
        } else {
            placed
        };
        let left = self.removed(placed, who).await;
        self.look_again();
        Ok(!left?.listed())
    }

    pub async fn take_off_the_list(
        &self,
        box_id: &CloudBoxId,
        request: &str,
        who: &str,
    ) -> Result<(), CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let Some(record) = self.store.read(box_id)? else {
            return Err(CloudBoxError::NotFound);
        };
        if !record.listed() {
            return Ok(());
        }
        let refused = match self.placed(record.clone()).await {
            Ok(_) => Some(CloudBoxError::OnThisAccount),
            Err(CloudBoxError::OnAnotherAccount | CloudBoxError::AccountDisconnected) => None,
            Err(error) => Some(error),
        };
        if let Some(error) = refused {
            let cause = format!("{error}; request={request:?}");
            return Err(self.failed(&record, CloudBoxAction::RemoveRefused, cause, error, who));
        }
        let _home = self.home_lock.lock().await;
        self.not_a_home(&record, who).await?;
        let off = CloudBoxRecord {
            life: record.life.after(Event::TakenOff)?,
            ..record.clone()
        };
        let cause = format!("not_checked; request={request:?}");
        self.end(&record, off, CloudBoxAction::TakenOffTheList, &cause, who)?;
        Ok(())
    }

    async fn not_a_home(&self, record: &CloudBoxRecord, who: &str) -> Result<(), CloudBoxError> {
        let Some(homes) = self.homes.get() else {
            return Ok(());
        };
        if !homes.is_home(&record.box_id).await? {
            return Ok(());
        }
        Err(self.failed(
            record,
            CloudBoxAction::RemoveRefused,
            "in_use_as_project_home".into(),
            CloudBoxError::InUse,
            who,
        ))
    }

    pub(super) async fn gives_up(
        &self,
        mut placed: Placed<'_>,
        answer: Answer<BoxMachine>,
        why: &MachineError,
    ) -> Result<(), CloudBoxError> {
        let life = placed.record.life.after(Event::Answered(answer))?;
        placed.record = self.given_up(&placed.record, life, &why.to_string(), NESSA)?;
        let left = self.removed(placed, NESSA).await;
        self.look_again();
        left.map(|_| ())
    }

    fn given_up(
        &self,
        record: &CloudBoxRecord,
        life: nessa_cloud_box_core::Life<BoxMachine>,
        why: &str,
        who: &str,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        let removing = CloudBoxRecord {
            life,
            ..record.clone()
        };
        self.end(record, removing, CloudBoxAction::RemoveRequested, why, who)
    }

    pub(super) async fn removed(
        &self,
        placed: Placed<'_>,
        who: &str,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        let record = placed.record;
        if record.state() != CloudBoxState::Removing {
            return Ok(record);
        }
        let machine = record.machine()?;
        for _ in 0..ROUNDS {
            let answer = placed.machines.remove(&machine).await;
            let (gone, action) = match answer {
                Ok(Removal::Removed) => (Gone::Deleted, CloudBoxAction::MachineDeleted),
                Ok(Removal::Pending) => (Gone::NotYet, CloudBoxAction::RemovalPending),
                Ok(Removal::Unkeyed) => (Gone::LostItsLabel, CloudBoxAction::RemovalLostItsLabel),
                Ok(Removal::NotFound) => (Gone::Nothing, CloudBoxAction::Removed),
                Err(error) => {
                    return Err(self.failed(
                        &record,
                        CloudBoxAction::RemoveFailed,
                        error.to_string(),
                        CloudBoxError::Machine(error),
                        who,
                    ));
                }
            };
            let life = record.life.after(Event::RemovalAnswered(gone))?;
            match gone {
                Gone::Nothing => {
                    let cause = match life.phase() {
                        Phase::Removed => "nothing_has_the_key",
                        _ => "never_used",
                    };
                    let after = CloudBoxRecord {
                        life,
                        ..record.clone()
                    };
                    return self.end(&record, after, action, cause, who);
                }
                Gone::Deleted | Gone::NotYet | Gone::LostItsLabel => {
                    self.record(super::event(
                        Some(&record),
                        &record,
                        action,
                        "cloud_answered".into(),
                        who,
                    ))?;
                    if gone == Gone::LostItsLabel {
                        self.mark_unlabelled(&record);
                    }
                    if gone != Gone::Deleted {
                        return Ok(record);
                    }
                }
            }
        }
        Ok(record)
    }
}
