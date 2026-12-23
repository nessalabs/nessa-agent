use super::*;
use nessa_agent_domain::agent_execution::subagents::{AgentLifetimeId, OwnershipMeaning};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

struct TestClock(AtomicU64);
impl Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
fn evidence() -> OwnershipEvidence {
    OwnershipEvidence {
        parent_lifetime: AgentLifetimeId::new("parent").unwrap(),
        child_lifetime: None,
        close_operation: None,
        close_detail: None,
        before: OwnershipMeaning::Absent,
        after: OwnershipMeaning::Open,
        cause: None,
        initiator: Initiator::Runtime,
    }
}
#[tokio::test]
async fn ownership_audit_retry_retains_first_observation_after_clock_and_adapter_restart() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("ownership");
    let clock = Arc::new(TestClock(42.into()));
    let audit = DurableOwnershipAudit::new(directory.clone(), clock.clone()).unwrap();
    audit.record(&evidence()).await.unwrap();
    let files: Vec<_> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let first = std::fs::read(&files[0]).unwrap();
    let value: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(value["observedAtMs"], 42);
    assert_eq!(value["parentLifetime"], "parent");
    assert_eq!(value["before"], "Absent");
    assert_eq!(value["after"], "Open");
    assert_eq!(value["initiator"]["kind"], "runtime");
    clock.0.store(900, Ordering::SeqCst);
    drop(audit);
    let restarted = DurableOwnershipAudit::new(directory.clone(), clock).unwrap();
    restarted.record(&evidence()).await.unwrap();
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    assert_eq!(std::fs::read(&files[0]).unwrap(), first);
    std::fs::remove_file(&files[0]).unwrap();
    std::fs::remove_dir(&directory).unwrap();
    std::fs::write(&directory, b"not a directory").unwrap();
    assert_eq!(
        restarted.record(&evidence()).await,
        Err(PortFailure::Uncertain)
    );
}

#[tokio::test]
async fn spec_devrun_010_each_step_of_a_helper_is_told_once_and_no_step_of_its_parent() {
    let root = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock(42.into()));
    let audit = DurableOwnershipAudit::new(root.path().join("ownership"), clock).unwrap();
    let steps = [
        (OwnershipMeaning::Reserved, "helper.requested"),
        (OwnershipMeaning::Prepared, "helper.prepared"),
        (OwnershipMeaning::Attached, "helper.agent_started"),
        (OwnershipMeaning::Ready, "helper.ready"),
        (OwnershipMeaning::TaskAdmitted, "helper.task_given"),
        (OwnershipMeaning::Unconfirmed, "helper.unconfirmed"),
        (OwnershipMeaning::Draining, "helper.stopping"),
        (OwnershipMeaning::Ended, "helper.ended_without_task"),
        (OwnershipMeaning::StartupFailed, "helper.start_failed"),
    ];
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(&evidence()).await.unwrap();
        for (after, _) in &steps {
            let step = OwnershipEvidence {
                child_lifetime: Some(AgentLifetimeId::new("child").unwrap()),
                after: after.clone(),
                ..evidence()
            };
            audit.record(&step).await.unwrap();
            audit.record(&step).await.unwrap();
        }
    })
    .await;
    let expected = steps.map(|(_, name)| format!("{name} helper=child parent=parent"));
    assert_eq!(told, expected);
}
