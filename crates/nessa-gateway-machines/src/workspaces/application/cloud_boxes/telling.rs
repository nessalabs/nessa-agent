use super::CloudBoxAuditEvent;
use crate::workspaces::domain::CloudBoxState;
use nessa_telemetry::{Fact, Run};

pub(super) fn tell(event: &CloudBoxAuditEvent) {
    let run = Run::here();
    for name in names(event).into_iter().flatten() {
        let fact = Fact::new(name)
            .word("cloud", event.cloud.as_str())
            .word("cause", event.action);
        run.raise(match event.failure {
            Some(failure) => fact.word("failure", failure),
            None => fact,
        });
    }
}

fn names(event: &CloudBoxAuditEvent) -> [Option<&'static str>; 2] {
    let being_made = matches!(
        event.before,
        Some(CloudBoxState::Asking | CloudBoxState::SettingUp)
    );
    let told = match event.action {
        "create_requested" => Some("cloud_box.create_requested"),
        "set_up" => Some("cloud_box.created"),
        "machine_not_answered" => Some("cloud_box.create_failed"),
        "setup_failed" | "not_ready" | "not_reached" | "not_read" | "wake_failed" | "refused"
            if being_made =>
        {
            Some("cloud_box.create_failed")
        }
        "wake_requested" => Some("cloud_box.start_requested"),
        "woken" | "enrolled_again" => Some("cloud_box.started"),
        "setup_failed" | "not_ready" | "not_reached" | "not_read" | "wake_failed" | "refused" => {
            Some("cloud_box.start_failed")
        }
        "sleep_requested" => Some("cloud_box.stop_requested"),
        "sleep_completed" => Some("cloud_box.stopped"),
        "sleep_refused" | "sleep_not_taken" | "sleep_unsettled" => Some("cloud_box.stop_failed"),
        "remove_requested" => Some("cloud_box.delete_requested"),
        "removed" | "swept" => Some("cloud_box.deleted"),
        "remove_failed" | "remove_refused" | "remove_not_saved" | "sweep_failed" => {
            Some("cloud_box.delete_failed")
        }
        _ => None,
    };
    let left_running = match event.action {
        "sleep_not_taken"
        | "sleep_unsettled"
        | "remove_failed"
        | "sweep_failed"
        | "sweep_pending"
        | "sweep_lost_its_label"
        | "removal_lost_its_label"
        | "taken_off_the_list"
        | "stop_refused_failed" => true,
        "refused" => event.failure != Some("machine_gone"),
        _ => false,
    };
    [told, left_running.then_some("cloud_box.left_running")]
}
