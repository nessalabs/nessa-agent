use super::{bring_up::about_the_box, now_ms, CloudBoxAction, CloudBoxes, Placed};
use crate::workspaces::domain::{
    CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState, CloudBoxSummary, Power,
};
use nessa_timer::clock;
use std::time::Duration;
use workspace_sdk::domain::machines::StopReason;

impl CloudBoxes {
    pub async fn sleep(
        &self,
        box_id: &CloudBoxId,
        who: &str,
    ) -> Result<CloudBoxSummary, CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let placed = self.placed(self.known(box_id)?).await?;
        let mut placed = self.settled(placed, who).await?;
        match placed.record.state() {
            CloudBoxState::Sleeping | CloudBoxState::Running => {}
            _ => return Err(CloudBoxError::NotActive),
        }
        let rests = self.standing(&placed).await? == Power::Rests;
        if rests && placed.record.power == Power::Rests {
            return Ok(self.summary(&placed.record));
        }
        if rests && self.may_still_start(&placed.record) {
            return Err(self.failed(
                &placed.record,
                CloudBoxAction::SleepUnsettled,
                "a_start_may_still_take_effect".into(),
                CloudBoxError::StopUnsettled,
                who,
            ));
        }
        if rests {
            placed.record = self.powered(
                &placed.record,
                Power::Rests,
                CloudBoxAction::SleepCompleted,
                "found",
                who,
            )?;
            return Ok(self.summary(&placed.record));
        }
        if placed.record.power == Power::Rests {
            placed.record = self.powered(
                &placed.record,
                Power::MayRun,
                CloudBoxAction::FoundRunning,
                "read",
                who,
            )?;
        }
        self.record(super::event(
            Some(&placed.record),
            &placed.record,
            CloudBoxAction::SleepRequested,
            "idle_or_user_request".into(),
            who,
        ))?;
        self.in_use.ends(box_id);
        self.drained(&placed, who).await?;
        let running = placed.record.clone();
        placed.record = match self.powered(
            &running,
            Power::Stopping,
            CloudBoxAction::Stopping,
            "drained",
            who,
        ) {
            Ok(stopping) => stopping,
            Err(
                error @ CloudBoxError::AuditDeliveryFailed {
                    operation: None, ..
                },
            ) => {
                let back = self.store.save(&running);
                self.reopen(&placed).await;
                return Err(back.err().unwrap_or(error));
            }
            Err(error) => {
                self.reopen(&placed).await;
                return Err(error);
            }
        };
        let asked_at = clock::now();
        let (_, machine) = placed.record.owned()?;
        if let Err(error) = placed.machines.stop(&machine, StopReason::Idle).await {
            tracing::warn!(%error, box_id = %box_id, "a cloud box stop answered with an error; settling it from the machine's state");
        }
        let placed = self.settle(placed, asked_at, who).await?;
        if placed.record.state() != CloudBoxState::Sleeping {
            return Err(CloudBoxError::StillRunning);
        }
        Ok(self.summary(&placed.record))
    }

    pub(super) async fn settled<'a>(
        &self,
        placed: Placed<'a>,
        who: &str,
    ) -> Result<Placed<'a>, CloudBoxError> {
        if placed.record.state() == CloudBoxState::Stopping {
            return self.settle(placed, clock::now(), who).await;
        }
        Ok(placed)
    }

    async fn drained(&self, placed: &Placed<'_>, who: &str) -> Result<(), CloudBoxError> {
        let (_, machine) = placed.record.owned()?;
        let drained = match placed.machines.connect(&machine, None).await {
            Ok(connection) => self.setup.drain(connection.as_ref()).await,
            Err(error) => Err(about_the_box(error)),
        };
        let error = match drained {
            Ok(true) => return Ok(()),
            Ok(false) => CloudBoxError::ActiveWorkInFlight,
            Err(error) => error,
        };
        self.reopen(placed).await;
        Err(self.failed(
            &placed.record,
            CloudBoxAction::SleepRefused,
            error.to_string(),
            error,
            who,
        ))
    }

    async fn settle<'a>(
        &self,
        mut placed: Placed<'a>,
        asked_at: nessa_timer::clock::Instant,
        who: &str,
    ) -> Result<Placed<'a>, CloudBoxError> {
        let deadline = asked_at + self.timing.stop_deadline;
        let (power, action, cause) = loop {
            let standing = self.standing(&placed).await;
            let past = clock::now() >= deadline;
            match standing {
                Ok(Power::Rests) => {
                    break (Power::Rests, CloudBoxAction::SleepCompleted, "stopped")
                }
                Ok(Power::MayRun) if past => {
                    break (
                        Power::MayRun,
                        CloudBoxAction::SleepNotTaken,
                        "stop_did_not_take_effect",
                    )
                }
                _ if !past => clock::sleep(self.timing.settle_poll).await,
                Ok(_) | Err(_) => {
                    let cause = match standing {
                        Err(error) => error.to_string(),
                        Ok(_) => "still_stopping".into(),
                    };
                    return Err(self.failed(
                        &placed.record,
                        CloudBoxAction::SleepUnsettled,
                        cause,
                        CloudBoxError::StopUnsettled,
                        who,
                    ));
                }
            }
        };
        let settled = self.powered(&placed.record, power, action, cause, who);
        if power == Power::MayRun {
            self.reopen(&placed).await;
        }
        placed.record = settled?;
        Ok(placed)
    }

    pub(super) fn may_still_start(&self, record: &CloudBoxRecord) -> bool {
        let since = Duration::from_millis(now_ms().saturating_sub(record.updated_at_ms));
        record.power == Power::MayRun && since < self.timing.stop_deadline
    }

    pub(super) fn powered(
        &self,
        record: &CloudBoxRecord,
        power: Power,
        action: CloudBoxAction,
        cause: &str,
        who: &str,
    ) -> Result<CloudBoxRecord, CloudBoxError> {
        let after = CloudBoxRecord {
            power,
            ..record.clone()
        };
        self.change(record, after, action, cause, who)
    }

    async fn reopen(&self, placed: &Placed<'_>) {
        let reopened = async {
            let (_, machine) = placed.record.owned()?;
            let connection = placed
                .machines
                .connect(&machine, None)
                .await
                .map_err(about_the_box)?;
            self.setup.reopen(connection.as_ref()).await
        };
        if let Err(error) = reopened.await {
            tracing::warn!(%error, box_id = %placed.record.box_id, "a drained cloud box gateway was not reopened; its next wake reopens it");
        }
    }
}
