use super::{CloudBoxAction, CloudBoxAuditEvent};
use crate::workspaces::domain::CloudBoxState;
use nessa_telemetry::{Fact, Run};

pub(super) fn tell(event: &CloudBoxAuditEvent) {
    let run = Run::here();
    let names = [
        name(event),
        may_still_cost(event).then_some("cloud_box.left_running"),
    ];
    for name in names.into_iter().flatten() {
        let fact = Fact::new(name)
            .word("cloud", event.cloud.as_str())
            .word("cause", event.action.as_str());
        run.raise(match event.failure {
            Some(failure) => fact.word("failure", failure),
            None => fact,
        });
    }
}

fn name(event: &CloudBoxAuditEvent) -> Option<&'static str> {
    use CloudBoxAction as Action;
    let being_made = matches!(
        event.before,
        Some(CloudBoxState::Asking | CloudBoxState::SettingUp)
    );
    Some(match event.action {
        Action::CreateRequested => "cloud_box.create_requested",
        Action::SetUp => "cloud_box.created",
        Action::MachineNotAnswered => "cloud_box.create_failed",
        Action::SetupFailed
        | Action::NotReady
        | Action::NotReached
        | Action::NotRead
        | Action::WakeFailed
        | Action::Refused => {
            if being_made {
                "cloud_box.create_failed"
            } else {
                "cloud_box.start_failed"
            }
        }
        Action::WakeRequested => "cloud_box.start_requested",
        Action::Woken | Action::EnrolledAgain => "cloud_box.started",
        Action::SleepRequested => "cloud_box.stop_requested",
        Action::SleepCompleted => "cloud_box.stopped",
        Action::SleepRefused | Action::SleepNotTaken | Action::SleepUnsettled => {
            "cloud_box.stop_failed"
        }
        Action::RemoveRequested => "cloud_box.delete_requested",
        Action::Removed | Action::Swept => "cloud_box.deleted",
        Action::RemoveFailed
        | Action::RemoveRefused
        | Action::RemoveNotSaved
        | Action::SweepFailed => "cloud_box.delete_failed",
        Action::NotSaved => "cloud_box.not_saved",
        Action::MachineSaved
        | Action::Starting
        | Action::Stopping
        | Action::FoundRunning
        | Action::FoundAtRest
        | Action::RefusedSeen
        | Action::StopRefusedRequested
        | Action::StopRefusedTaken
        | Action::StopRefusedFailed
        | Action::MachineDeleted
        | Action::RemovalPending
        | Action::RemovalLostItsLabel
        | Action::TakenOffTheList
        | Action::SweepRequested
        | Action::SweepFoundNothing
        | Action::SweepPending
        | Action::SweepLostItsLabel
        | Action::Renamed
        | Action::AccountRecognised => return None,
    })
}

fn may_still_cost(event: &CloudBoxAuditEvent) -> bool {
    use CloudBoxAction as Action;
    match event.action {
        Action::SleepNotTaken
        | Action::SleepUnsettled
        | Action::RemoveFailed
        | Action::SweepFailed
        | Action::SweepPending
        | Action::SweepLostItsLabel
        | Action::RemovalLostItsLabel
        | Action::TakenOffTheList
        | Action::StopRefusedFailed => true,
        Action::Refused => event.failure != Some("machine_gone"),
        Action::CreateRequested
        | Action::MachineSaved
        | Action::MachineNotAnswered
        | Action::SetupFailed
        | Action::SetUp
        | Action::EnrolledAgain
        | Action::Starting
        | Action::NotReached
        | Action::NotRead
        | Action::NotReady
        | Action::WakeRequested
        | Action::WakeFailed
        | Action::Woken
        | Action::RefusedSeen
        | Action::StopRefusedRequested
        | Action::StopRefusedTaken
        | Action::SleepRequested
        | Action::Stopping
        | Action::SleepCompleted
        | Action::SleepRefused
        | Action::FoundRunning
        | Action::FoundAtRest
        | Action::RemoveRequested
        | Action::MachineDeleted
        | Action::RemovalPending
        | Action::Removed
        | Action::RemoveRefused
        | Action::RemoveNotSaved
        | Action::SweepRequested
        | Action::Swept
        | Action::SweepFoundNothing
        | Action::Renamed
        | Action::AccountRecognised
        | Action::NotSaved => false,
    }
}
