use std::path::Path;

use nessa_auth::application::ports::Clock;
use nessa_gateway_machines::agents::application::{
    AgentEnabler, EnablementAttempt, EnablementAudit, EnablementAuditFailed, EnablementCommand,
    EnablementCommands, EnablementOutcome, EnablementRefusal, EnablementState, EnablerRefusal,
    NativeHooksError,
};
use nessa_gateway_machines::agents::infrastructure::NativeHooksPreferences;

use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::AgentsSetNativeHooksError;

use super::*;

#[tokio::test]
async fn agents_are_listed_or_the_gateway_says_why_not() {
    let area = AgentProgramsArea::new(parts());
    assert_eq!(
        call::<AgentsList>(&area, json!({})).await,
        nothing("conversations_not_configured")
    );
    let mut broken = parts();
    broken.shown.listing = Some(Arc::new(Unlistable));
    assert_eq!(
        call::<AgentsList>(&AgentProgramsArea::new(broken), json!({})).await,
        nothing("temporarily_unavailable")
    );
    let described = call::<AgentsDescribe>(&area, json!({})).await.unwrap();
    assert!(!described["agents"].as_array().unwrap().is_empty());
}

struct ClockAtOne;

impl Clock for ClockAtOne {
    fn unix_milliseconds(&self) -> u64 {
        1
    }
}

fn with_hooks(directory: &Path) -> AgentProgramsArea {
    let hooks = NativeHooksPreferences::open(directory.to_owned(), Arc::new(ClockAtOne)).unwrap();
    let mut parts = parts();
    parts.shown.native_hooks = Some(hooks);
    parts.shown.listing = Some(Arc::new(catalog()));
    AgentProgramsArea::new(parts)
}

fn hooks_on(request_id: &str) -> Value {
    json!({ "requestId": request_id, "agent": "claude", "enabled": true })
}

#[tokio::test]
async fn an_agent_may_run_its_own_hooks_and_who_asked_is_recorded() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("data");
    let area = with_hooks(&directory);
    let set = call::<AgentsSetNativeHooks>(&area, hooks_on("turn")).await;
    assert_eq!(set, Ok(hooks_on("turn")));
    let listed = call::<AgentsList>(&area, json!({})).await.unwrap();
    assert_eq!(
        listed["nativeHooks"],
        json!({ "claude": "on", "codex": "on" })
    );
    let off = json!({ "requestId": "off", "agent": "claude", "enabled": false });
    assert_eq!(
        call::<AgentsSetNativeHooks>(&area, off.clone()).await,
        Ok(off)
    );
    let listed = call::<AgentsList>(&area, json!({})).await.unwrap();
    assert_eq!(
        listed["nativeHooks"],
        json!({ "claude": "off", "codex": "on" })
    );
    let recorded = std::fs::read_dir(directory.join("audit").join("native-hooks"))
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .find(|text| text.contains("\"phase\":\"requested\""))
        .unwrap();
    let recorded: Value = serde_json::from_str(&recorded).unwrap();
    assert_eq!(recorded["initiator"]["kind"], "agent");
}

#[tokio::test]
async fn hooks_that_can_not_be_changed_say_so() {
    assert_eq!(
        call::<AgentsSetNativeHooks>(&AgentProgramsArea::new(parts()), hooks_on("turn")).await,
        nothing("conversations_not_configured")
    );
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("data");
    let area = with_hooks(&directory);
    assert_eq!(
        call::<AgentsSetNativeHooks>(&area, hooks_on("")).await,
        nothing("invalid_request")
    );
    let audit = directory.join("audit");
    std::fs::remove_dir_all(&audit).unwrap();
    std::fs::write(&audit, "").unwrap();
    assert_eq!(
        call::<AgentsSetNativeHooks>(&area, hooks_on("turn")).await,
        unknown("agent_runtime_audit_failed")
    );
}

#[test]
fn hooks_that_were_not_stored_or_interrupted_may_be_in_effect() {
    type Refusal = Refused<AgentsSetNativeHooksError>;
    assert!(matches!(
        Refusal::from(NativeHooksError::Storage),
        Refused::Unknown(AgentsSetNativeHooksError::AgentRuntimeStorageFailed)
    ));
    assert!(matches!(
        Refusal::from(NativeHooksError::Interrupted),
        Refused::UnknownShared(SharedRefusal::Unavailable)
    ));
}

#[tokio::test]
async fn a_launch_source_is_refused_where_none_is_kept() {
    let mock = |agent: &str| json!({ "requestId": "r", "agent": agent, "source": "mock" });
    let none_kept = AgentProgramsArea::new(parts());
    assert_eq!(
        call::<AgentsSetLaunchSource>(&none_kept, mock("codex")).await,
        nothing("conversations_not_configured")
    );
    assert_eq!(
        call::<AgentsApplyLaunchSources>(&none_kept, json!({ "requestId": "r" })).await,
        nothing("conversations_not_configured")
    );
}

struct Enabler(Result<(), EnablerRefusal>);

impl AgentEnabler for Enabler {
    fn state(&self, _: AgentId) -> Option<EnablementState> {
        None
    }

    fn set_enabled(
        &self,
        command: &EnablementCommand,
    ) -> Result<EnablementOutcome, EnablerRefusal> {
        assert_eq!(command.initiator.caller_kind, "agent");
        assert_eq!(command.launch_digest.is_some(), command.enabled);
        self.0.clone().map(|()| EnablementOutcome {
            agent: command.agent,
            enabled: command.enabled,
            launch_digest: digest(),
            previous_digest: None,
            snapshot: 7,
            gateway_epoch: "epoch".into(),
        })
    }
}

struct Audit(Result<EnablementAttempt, EnablementAuditFailed>);

impl EnablementAudit for Audit {
    fn requested(
        &self,
        _: &EnablementCommand,
        _: Option<&EnablementState>,
    ) -> Result<EnablementAttempt, EnablementAuditFailed> {
        self.0.clone()
    }

    fn finished(
        &self,
        _: &EnablementCommand,
        _: u32,
        _: &Result<EnablementOutcome, EnablementRefusal>,
    ) -> Result<(), EnablementAuditFailed> {
        Ok(())
    }
}

fn digest() -> String {
    "a".repeat(64)
}

fn enabling(
    audit: Result<EnablementAttempt, EnablementAuditFailed>,
    enabler: Result<(), EnablerRefusal>,
) -> AgentProgramsArea {
    let mut parts = parts();
    let commands = EnablementCommands::new(Arc::new(Enabler(enabler)), Arc::new(Audit(audit)));
    parts.enablements = Some(Arc::new(commands));
    AgentProgramsArea::new(parts)
}

fn on() -> Value {
    json!({ "agent": "quokka", "enabled": true, "launchDigest": digest(), "requestId": "r" })
}

#[tokio::test]
async fn an_agent_is_enabled_for_the_launch_that_was_approved() {
    let area = enabling(Ok(EnablementAttempt::Run(1)), Ok(()));
    let off = json!({
        "agent": "quokka", "enabled": false, "launchDigest": digest(), "requestId": "r"
    });
    for (asked, enabled) in [(on(), true), (off, false)] {
        assert_eq!(
            call::<AgentsSetEnabled>(&area, asked).await,
            Ok(json!({
                "agent": "quokka", "enabled": enabled, "snapshotId": 7, "gatewayEpoch": "epoch"
            }))
        );
    }
    for params in [
        json!({ "agent": "quokka", "enabled": true, "requestId": "r" }),
        json!({ "agent": "quokka", "enabled": true, "launchDigest": "short", "requestId": "r" }),
        json!({ "agent": "quokka", "enabled": false, "launchDigest": "short", "requestId": "r" }),
        json!({ "agent": "", "enabled": false, "requestId": "r" }),
        json!({ "agent": "quokka", "enabled": false, "requestId": "" }),
    ] {
        assert_eq!(
            call::<AgentsSetEnabled>(&area, params).await,
            nothing("invalid_request")
        );
    }
}

#[tokio::test]
async fn an_enablement_that_is_refused_says_whether_it_may_be_in_effect() {
    let run = || Ok(EnablementAttempt::Run(1));
    for (audit, enabler, expected) in [
        (
            run(),
            EnablerRefusal::NotCatalogAgent,
            nothing("not_a_catalog_agent"),
        ),
        (
            run(),
            EnablerRefusal::LaunchChanged,
            nothing("launch_changed"),
        ),
        (
            run(),
            EnablerRefusal::Storage,
            unknown("agent_runtime_storage_failed"),
        ),
        (
            run(),
            EnablerRefusal::Unaudited,
            unknown("agent_runtime_audit_failed"),
        ),
        (
            run(),
            EnablerRefusal::Stale,
            unknown("temporarily_unavailable"),
        ),
        (
            Ok(EnablementAttempt::Reused),
            EnablerRefusal::Invalid,
            nothing("request_reused"),
        ),
        (
            Err(EnablementAuditFailed),
            EnablerRefusal::Invalid,
            unknown("agent_runtime_audit_failed"),
        ),
    ] {
        let area = enabling(audit, Err(enabler));
        assert_eq!(call::<AgentsSetEnabled>(&area, on()).await, expected);
    }
    assert_eq!(
        call::<AgentsSetEnabled>(&AgentProgramsArea::new(parts()), on()).await,
        nothing("conversations_not_configured")
    );
}
