//! The record on disk is the only evidence a warm-up ever happened, so what it
//! says about cause, initiator and failure is the behaviour, not a detail of
//! the writer.
use super::{DurableWarmUpAudit, ProviderFailure, WarmUpAudit, WarmUpAuditRecord};
use crate::agent_warm_up::application::WarmUpFault;
use crate::agent_warm_up::domain::{RuntimeFingerprint, WarmUpCause, WarmUpState};
use nessa_agent_engine::handles::{EvidenceFault, ProviderFault, StartFault};
use nessa_agent_ports::agent_execution::{
    agents::{AgentStartupContext, AgentStartupPhase, AgentStartupStep},
    permissions::ActionContext,
    sessions::StorageError,
};
use std::path::Path;

fn runtime() -> RuntimeFingerprint {
    RuntimeFingerprint::new("claude-acp", "claude-sonnet-5", "sha256:aa").unwrap()
}

fn initiator() -> ActionContext {
    ActionContext::new("gateway", "runtime_warm_up", "correlation").unwrap()
}

fn record(failure: Option<ProviderFailure>) -> WarmUpAuditRecord {
    WarmUpAuditRecord {
        runtime: runtime(),
        before: WarmUpState::Cold,
        after: if failure.is_some() {
            WarmUpState::Cold
        } else {
            WarmUpState::Warmed
        },
        cause: WarmUpCause::AutomaticPreparation,
        initiator: initiator(),
        session_id: failure.is_none().then(|| "provider-session".to_owned()),
        failure,
        correlation_id: "correlation".into(),
        requested_at_ms: 1_000,
        observed_at_ms: 2_000,
    }
}

/// The single record in `directory`, parsed.
fn written(directory: &Path) -> serde_json::Value {
    let mut entries: Vec<_> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "one attempt, one record");
    serde_json::from_slice(&std::fs::read(entries.pop().unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn a_completed_warm_up_names_an_automatic_cause_and_the_gateway_as_initiator() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("warm-up");
    let audit = DurableWarmUpAudit::new(directory.clone()).unwrap();
    audit.record(record(None)).await.unwrap();

    let value = written(&directory);
    assert_eq!(value["kind"], "agent_runtime_warm_up");
    // Nobody asked for this, and the record says so rather than naming a person.
    assert_eq!(value["cause"], "automatic_runtime_warm_up");
    assert_eq!(value["initiator"]["principalId"], "gateway");
    assert_eq!(value["initiator"]["surfaceId"], "runtime_warm_up");
    assert_eq!(value["initiator"]["requestId"], "correlation");
    assert_eq!(value["target"]["provider"], "claude-acp");
    assert_eq!(value["target"]["model"], "claude-sonnet-5");
    assert_eq!(value["target"]["configuration"], "sha256:aa");
    assert_eq!(value["target"]["sessionId"], "provider-session");
    assert_eq!(value["transition"]["before"], "cold");
    assert_eq!(value["transition"]["after"], "warmed");
    assert!(value["failure"].is_null());
    assert_eq!(value["requestedAtMs"], 1_000);
    assert_eq!(value["observedAtMs"], 2_000);
}

/// The step that ran out of budget is the reason a reader opens one of these,
/// so it is a field they can branch on rather than a rendered Rust enum.
#[tokio::test]
async fn a_failed_warm_up_records_the_startup_step_as_data() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("warm-up");
    let audit = DurableWarmUpAudit::new(directory.clone()).unwrap();
    audit
        .record(record(Some(ProviderFailure {
            cause: WarmUpFault::Start(StartFault::TookTooLong(AgentStartupStep::new(
                AgentStartupPhase::Session,
                AgentStartupContext::Restored,
            ))),
            also: Vec::new(),
            cleanup_unconfirmed: true,
        })))
        .await
        .unwrap();

    let value = written(&directory);
    assert_eq!(value["transition"]["after"], "cold", "nothing was warmed");
    assert!(value["target"]["sessionId"].is_null());
    assert_eq!(value["failure"]["error"]["kind"], "startup_deadline");
    assert_eq!(value["failure"]["error"]["step"], "session_resume");
    assert_eq!(value["failure"]["error"]["context"], "restored");
    // A launch that may still be running is not a clean failure.
    assert_eq!(value["failure"]["cleanupUnconfirmed"], true);
}

#[tokio::test]
async fn spec_devrun_010_a_warm_up_is_told_with_the_kind_of_its_failure() {
    use nessa_telemetry::Fact;
    let root = tempfile::tempdir().unwrap();
    let audit = DurableWarmUpAudit::new(root.path().join("warm-up")).unwrap();
    let failed = || {
        record(Some(ProviderFailure {
            cause: provider(ProviderFault::Lost("a private path".into())),
            also: Vec::new(),
            cleanup_unconfirmed: false,
        }))
    };
    let told = nessa_telemetry::testing::told_in(async {
        audit.record(record(None)).await.unwrap();
        audit.record(failed()).await.unwrap();
    })
    .await;
    assert_eq!(told, ["agent.warmed_up", "agent.warm_up_failed"]);
    assert_eq!(
        super::fact(&failed()),
        Fact::new("agent.warm_up_failed")
            .word("cause", "automatic_runtime_warm_up")
            .id("provider", "claude-acp")
            .id("failure", "transport")
    );
}

#[tokio::test]
async fn every_failure_a_warm_up_can_reach_is_discriminated() {
    let root = tempfile::tempdir().unwrap();
    let start = WarmUpFault::Start;
    for (index, (cause, kind)) in [
        (start(StartFault::NotOffered), "agent_unavailable"),
        (start(StartFault::Interrupted), "interrupted"),
        (start(StartFault::Closed), "closed"),
        (
            start(StartFault::ContextNotRestored { said: None }),
            "context_not_restored",
        ),
        (
            start(StartFault::Unrecorded(EvidenceFault::Audit)),
            "audit_failure",
        ),
        (
            start(StartFault::Unrecorded(EvidenceFault::Store)),
            "record_not_saved",
        ),
        (start(StartFault::Store(StorageError::Busy)), "storage"),
        (
            start(StartFault::Settings("bad path".into())),
            "configuration",
        ),
        (
            start(StartFault::Unsupported("no resume".into())),
            "unsupported",
        ),
        (
            provider(ProviderFault::SignIn { said: None }),
            "authentication_required",
        ),
        (
            provider(ProviderFault::Refused {
                code: -32000,
                said: None,
            }),
            "provider",
        ),
        (provider(ProviderFault::Silent), "deadline"),
        (
            provider(ProviderFault::Lost("pipe closed".into())),
            "transport",
        ),
        (
            provider(ProviderFault::BrokeProtocol("bad frame".into())),
            "protocol",
        ),
        (provider(ProviderFault::Overran), "other"),
        (WarmUpFault::Initiator("bad actor".into()), "invalid_input"),
        (WarmUpFault::Unfinished, "unfinished"),
    ]
    .into_iter()
    .enumerate()
    {
        let directory = root.path().join(format!("warm-up-{index}"));
        let audit = DurableWarmUpAudit::new(directory.clone()).unwrap();
        audit
            .record(record(Some(ProviderFailure {
                cause,
                also: Vec::new(),
                cleanup_unconfirmed: false,
            })))
            .await
            .unwrap();
        let value = written(&directory);
        assert_eq!(value["failure"]["error"]["kind"], kind);
        assert_eq!(value["failure"]["cleanupUnconfirmed"], false);
    }
}

/// A sink that cannot accept evidence has to say so: the service refuses to
/// record completion on an audit failure, so swallowing this would let an
/// unrecorded transition look like one that never happened.
#[tokio::test]
async fn a_directory_that_cannot_be_written_reports_an_audit_failure() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("warm-up");
    let audit = DurableWarmUpAudit::new(directory.clone()).unwrap();
    // Replace the directory with a file: the next write has nowhere to land.
    std::fs::remove_dir_all(&directory).unwrap();
    std::fs::write(&directory, b"not a directory").unwrap();
    assert!(matches!(
        audit.record(record(None)).await,
        Err(crate::agent_warm_up::application::WarmUpError::Audit(_))
    ));
}

#[tokio::test]
async fn a_refused_sign_in_and_what_failed_after_it_are_both_kept() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("authentication");
    let audit = DurableWarmUpAudit::new(directory.clone()).unwrap();
    audit
        .record(record(Some(ProviderFailure {
            cause: provider(ProviderFault::SignIn {
                said: Some("expired".into()),
            }),
            also: vec!["the agent program may still run".into()],
            cleanup_unconfirmed: true,
        })))
        .await
        .unwrap();
    let value = written(&directory);
    assert_eq!(
        value["failure"],
        serde_json::json!({
            "error": {"kind": "authentication_required", "diagnostic": "expired"},
            "also": ["the agent program may still run"],
            "cleanupUnconfirmed": true,
        })
    );
    assert_eq!(value["transition"]["before"], "cold");
    assert_eq!(value["transition"]["after"], "cold");
    assert_eq!(value["cause"], "automatic_runtime_warm_up");
    assert_eq!(value["correlationId"], "correlation");
    assert_eq!(value["target"]["provider"], "claude-acp");
    assert_eq!(value["requestedAtMs"], 1000);
    assert_eq!(value["observedAtMs"], 2000);
}

fn provider(why: ProviderFault) -> WarmUpFault {
    WarmUpFault::Start(StartFault::Provider(why))
}
