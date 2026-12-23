//! ```text
//! Running ──drain refused──▶ Running (active work)
//! Running ──drained, Stopping saved, stop asked──▶ Stopping
//! Stopping ──machine reads resting or gone──▶ Sleeping
//! Stopping ──machine still running past the deadline──▶ Running, reopened
//! Stopping ──anything else──▶ Stopping (cloud_box_stopping; asked again later)
//! wake or sleep of a Stopping box settles it first
//! ```
use super::{bring_up::about_the_box, CloudBoxes, Placed};
use crate::workspaces::domain::{
    CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState, CloudBoxSummary, Power,
};
use nessa_timer::clock;
use workspace_sdk::domain::machines::{MachineError, MachineState, StopReason};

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
            CloudBoxState::Sleeping => return Ok(self.summary(&placed.record)),
            CloudBoxState::Running => {}
            _ => return Err(CloudBoxError::NotActive),
        }
        if self.standing(&placed).await? == Power::Rests {
            placed.record = self.powered(
                &placed.record,
                Power::Rests,
                "sleep_completed",
                "found",
                who,
            )?;
            return Ok(self.summary(&placed.record));
        }
        self.record(super::event(
            Some(&placed.record),
            &placed.record,
            "sleep_requested",
            "idle_or_user_request".into(),
            who,
        ))?;
        self.drained(&placed, who).await?;
        let running = placed.record.clone();
        placed.record = match self.powered(&running, Power::Stopping, "stopping", "drained", who) {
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
            "sleep_refused",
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
                Ok(Power::Rests) => break (Power::Rests, "sleep_completed", "stopped"),
                Ok(Power::MayRun) if past => {
                    break (Power::MayRun, "sleep_not_taken", "stop_did_not_take_effect")
                }
                _ if !past => clock::sleep(self.timing.settle_poll).await,
                Ok(_) | Err(_) => {
                    let cause = match standing {
                        Err(error) => error.to_string(),
                        Ok(_) => "still_stopping".into(),
                    };
                    return Err(self.failed(
                        &placed.record,
                        "sleep_unsettled",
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

    async fn standing(&self, placed: &Placed<'_>) -> Result<Power, CloudBoxError> {
        let (own, machine) = placed.record.owned()?;
        let seen = match placed.machines.state(&machine).await {
            Ok(seen) => seen,
            Err(MachineError::Ambiguous) => return Ok(Power::Rests),
            Err(error) => return Err(CloudBoxError::Machine(error)),
        };
        Ok(match seen {
            None => Power::Rests,
            Some(seen) if seen.machine.id() != Some(own.id.as_str()) => Power::Rests,
            Some(seen) => power_of(seen.state),
        })
    }

    fn powered(
        &self,
        record: &CloudBoxRecord,
        power: Power,
        action: &'static str,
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

pub(super) fn power_of(state: MachineState) -> Power {
    match state {
        MachineState::Starting | MachineState::Running | MachineState::Failed => Power::MayRun,
        MachineState::Stopping => Power::Stopping,
        MachineState::Stopped | MachineState::Removing => Power::Rests,
    }
}
