use super::{bring_up::about_the_box, CloudBoxes, Placed};
use crate::workspaces::domain::{CloudBoxError, CloudBoxRecord, Power};
use workspace_sdk::domain::machines::{Inventory, Labels, MachineError, MachineState, MachineView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    Own(MachineState),
    GivenUp,
    Another,
    LostItsLabel,
    Nothing,
}

impl CloudBoxes {
    pub(super) async fn seen(&self, placed: &Placed<'_>) -> Result<Seen, CloudBoxError> {
        let (own, machine) = placed.record.owned()?;
        let another = match placed.machines.state(&machine).await {
            Ok(Some(seen)) if seen.machine.id() == Some(own.id.as_str()) => {
                return Ok(match seen.retired {
                    true => Seen::GivenUp,
                    false => Seen::Own(seen.state),
                });
            }
            Ok(Some(_)) | Err(MachineError::Ambiguous) => true,
            Ok(None) => false,
            Err(error) => return Err(about_the_box(error)),
        };
        let inventory = placed
            .machines
            .list(&Labels::default())
            .await
            .map_err(about_the_box)?;
        let seen = seen_in(&placed.record, &inventory)?;
        if seen == Seen::LostItsLabel {
            self.mark_unlabelled(&placed.record);
        }
        Ok(match (seen, another) {
            (Seen::Nothing, true) => Seen::Another,
            _ => seen,
        })
    }

    pub(super) async fn standing(&self, placed: &Placed<'_>) -> Result<Power, CloudBoxError> {
        Ok(match self.seen(placed).await? {
            Seen::Own(state) => power_of(state),
            Seen::GivenUp | Seen::Another | Seen::LostItsLabel => Power::MayRun,
            Seen::Nothing => Power::Rests,
        })
    }
}

pub(super) fn seen_in(
    record: &CloudBoxRecord,
    inventory: &Inventory,
) -> Result<Seen, CloudBoxError> {
    let (own, machine) = record.owned()?;
    if inventory.unkeyed.contains(&own.id) {
        return Ok(Seen::LostItsLabel);
    }
    let there = |view: &&MachineView| view.state != MachineState::Removing;
    let mut views = inventory.machines.iter().filter(there);
    if let Some(view) = views.find(|view| view.machine.id() == Some(own.id.as_str())) {
        return Ok(match (view.machine.key() == machine.key(), view.retired) {
            (false, _) => Seen::LostItsLabel,
            (true, true) => Seen::GivenUp,
            (true, false) => Seen::Own(view.state),
        });
    }
    let mut views = inventory.machines.iter().filter(there);
    Ok(
        match views.any(|view| view.machine.key() == machine.key()) {
            true => Seen::Another,
            false => Seen::Nothing,
        },
    )
}

pub(super) fn power_of(state: MachineState) -> Power {
    match state {
        MachineState::Starting | MachineState::Running | MachineState::Failed => Power::MayRun,
        MachineState::Stopping => Power::Stopping,
        MachineState::Stopped | MachineState::Removing => Power::Rests,
    }
}
