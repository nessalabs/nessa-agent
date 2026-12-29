use super::*;
use crate::agents::application::{
    Capture, CaptureState, CommandInitiator, FileIdentity, RuntimeUpdate, UpdateCommand, UpdatePlan,
};
use nessa_catalog::domain::CliVersion;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, UpdateTrouble};
use nessa_types::agents::AgentId;

struct Fixed;

impl Clock for Fixed {
    fn unix_milliseconds(&self) -> u64 {
        1_000
    }
}

fn requested(generation: u64) -> RequestedUpdate {
    RequestedUpdate {
        command: UpdateCommand {
            agent: None,
            request_id: "all".into(),
            initiator: CommandInitiator {
                organization_id: "org".into(),
                principal_id: "admin".into(),
                surface_id: "window".into(),
                caller_kind: "person".into(),
            },
            gateway_epoch: "epoch-1".into(),
        },
        update: RuntimeUpdate {
            agent: AgentId::KIRO,
            generation,
            plan: UpdatePlan {
                program: "/bin/kiro-cli".into(),
                identity: FileIdentity {
                    device: 1,
                    inode: 1,
                    length: 1,
                    modified_nanoseconds: 0,
                },
                version: CliVersion::parse("2.36.0").unwrap(),
                arguments: vec!["update".into()],
            },
            search_path: Vec::new(),
            capture: Capture {
                generation: crate::agents::application::CaptureGeneration::FIRST,
                state: CaptureState::InFlight,
            },
        },
    }
}

fn outcome(result: UpdateResult, state: RuntimeState) -> UpdateOutcome {
    UpdateOutcome {
        updater: UpdaterEnd::Finished,
        result,
        found: AgentRuntimeStatus {
            state,
            path: Some("/bin/kiro-cli".into()),
            version: Some("3.14.0".into()),
            ..AgentRuntimeStatus::resolving(AgentId::KIRO, 9)
        },
    }
}

#[tokio::test]
async fn spec_runupd_024_the_records_name_target_initiator_and_both_versions() {
    let directory = tempfile::tempdir().unwrap();
    let audit = DurableUpdateAudit::new(directory.path(), Arc::new(Fixed)).unwrap();
    let (first, second) = (requested(4), requested(8));
    let told = nessa_telemetry::testing::told_in(async {
        audit.requested(&first).unwrap();
        audit
            .finished(&first, &outcome(UpdateResult::Updated, RuntimeState::Ready))
            .unwrap();
        audit.requested(&second).unwrap();
        audit
            .finished(
                &second,
                &outcome(
                    UpdateResult::Trouble(UpdateTrouble::NotEnough),
                    RuntimeState::Outdated,
                ),
            )
            .unwrap();
    })
    .await;
    assert_eq!(
        told,
        [
            "agent.update_requested",
            "agent.updated",
            "agent.update_requested",
            "agent.update_failed"
        ]
    );
    let read = |requested, phase| {
        let name = audit.name(requested, phase);
        audit.records.read(&name).ok().flatten().unwrap()
    };
    let record = read(&first, REQUESTED);
    assert_eq!(
        record["target"],
        json!({ "agent": "kiro", "path": "/bin/kiro-cli" })
    );
    assert_eq!(record["cause"], "caller_requested");
    assert_eq!(record["initiator"]["principalId"], "admin");
    assert_eq!(record["correlationId"], r#"["admin","all"]"#);
    assert_eq!(record["transition"]["observedBefore"]["version"], "2.36.0");
    assert_eq!(
        record["transition"]["requested"]["arguments"],
        json!(["update"])
    );
    let record = read(&first, OUTCOME);
    assert_eq!(record["transition"]["outcome"], "updated");
    assert_eq!(record["transition"]["before"]["version"], "2.36.0");
    assert_eq!(record["transition"]["after"]["version"], "3.14.0");
    let record = read(&second, OUTCOME);
    assert_eq!(record["transition"]["outcome"], "not_enough");
    assert_eq!(
        record["transition"]["after"]["state"],
        "agent_runtime_outdated"
    );
}
