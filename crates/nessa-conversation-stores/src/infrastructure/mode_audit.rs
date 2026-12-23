use super::evidence_record::told_id;
use crate::application::{
    ConversationAgentSwitch, ConversationError, ConversationFuture, ConversationModeApplication,
    ConversationModeAudit, ConversationModeAuditPhase, ConversationModeRequest, SwitchAuditPhase,
};
use nessa_auth::application::ports::Clock;
use nessa_conversation_core::selection::Cause;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct DurableConversationModeAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}
impl DurableConversationModeAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}
impl ConversationModeAudit for DurableConversationModeAudit {
    fn record_switch(
        &self,
        request: ConversationAgentSwitch,
        phase: SwitchAuditPhase,
        fallback: Option<Cause>,
    ) -> ConversationFuture<'_, ()> {
        let name = match phase {
            SwitchAuditPhase::Requested => "requested",
            SwitchAuditPhase::PriorStopped => "prior_stopped",
            SwitchAuditPhase::Opened => "opened",
            SwitchAuditPhase::Verified => "verified",
            SwitchAuditPhase::HistorySaved => "history_saved",
            SwitchAuditPhase::Applied => "applied",
            SwitchAuditPhase::NotApplied => "not_applied",
        };
        let digest = Sha256::digest(
            format!("{}:{}:{name}", request.conversation_id, request.request_id).as_bytes(),
        );
        let id = format!("conversation-switch-{digest:x}");
        let before = json!({
            "agent": request.prior_agent.name(),
            "model": request.prior_model.as_str(),
            "approvalMode": request.prior_mode.as_str(),
        });
        let requested = json!({
            "agent": request.requested_agent.name(),
            "model": request.requested_model.as_str(),
            "approvalMode": request.target_mode.as_str(),
        });
        let value = json!({
            "recordId": id,
            "kind": "conversation_switch",
            "target": {
                "conversationId": request.conversation_id.to_string(),
                "organizationId": request.organization_id.as_str(),
            },
            "transition": {
                "phase": name,
                "before": before,
                "requested": requested,
                "after": match phase {
                    SwitchAuditPhase::Applied => Some(&requested),
                    SwitchAuditPhase::NotApplied => Some(&before),
                    _ => None,
                },
                "failureCode": if phase == SwitchAuditPhase::NotApplied { request.failure_code } else { None },
            },
            "cause": request.origin.as_str(),
            "nativeFailure": fallback.map(super::store::cause_name),
            "initiator": {
                "principalId": request.initiator_principal_id.as_str(),
                "surfaceId": request.initiator_surface_id,
            },
            "correlationId": request.request_id,
            "requestedAtMs": request.requested_at_ms,
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        let fact = switch_fact(&request, phase);
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }

    fn record(
        &self,
        request: ConversationModeRequest,
        phase: ConversationModeAuditPhase,
    ) -> ConversationFuture<'_, ()> {
        let phase_name = match phase {
            ConversationModeAuditPhase::Application => "application",
            ConversationModeAuditPhase::RecoveryRestored => "recovery_restored",
            ConversationModeAuditPhase::RecoveryApplied => "recovery_applied",
        };
        let application = request.application.map(|application| match application {
            ConversationModeApplication::Deferred => "deferred",
            ConversationModeApplication::Applied => "applied",
            ConversationModeApplication::Refused => "refused",
            ConversationModeApplication::Uncertain => "uncertain",
        });
        let correlation = format!(
            "{}:{}:{phase_name}",
            request.conversation_id, request.request_id
        );
        let digest = Sha256::digest(correlation.as_bytes());
        let id = format!("conversation-mode-{digest:x}");
        let value = json!({
            "recordId": id,
            "kind": "conversation_approval_mode",
            "target": {
                "conversationId": request.conversation_id.to_string(),
                "organizationId": request.organization_id.as_str(),
                "principalId": request.initiator_principal_id.as_str(),
            },
            "transition": {
                "before": request.prior.as_str(),
                "requested": request.requested.as_str(),
                "application": application,
                "phase": phase_name,
                "committedAfterRecovery": match phase {
                    ConversationModeAuditPhase::RecoveryRestored => Some(request.prior.as_str()),
                    ConversationModeAuditPhase::RecoveryApplied => Some(request.requested.as_str()),
                    ConversationModeAuditPhase::Application => None,
                },
            },
            "cause": match phase {
                ConversationModeAuditPhase::Application => "caller_requested",
                ConversationModeAuditPhase::RecoveryRestored | ConversationModeAuditPhase::RecoveryApplied => "unfinished_change_recovery",
            },
            "initiator": if matches!(phase, ConversationModeAuditPhase::Application) {
                json!({"kind":"person","principalId":request.initiator_principal_id.as_str(),
                    "surfaceId":request.initiator_surface_id})
            } else {
                json!({"kind":"system","originalPrincipalId":request.initiator_principal_id.as_str(),
                    "originalSurfaceId":request.initiator_surface_id})
            },
            "correlationId": request.request_id,
            "requestedAtMs": request.requested_at_ms,
            // This is when the adapter observed the phase for durable delivery,
            // not the unknown time of an external provider effect.
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        let fact = mode_fact(&request, phase);
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

fn switch_fact(request: &ConversationAgentSwitch, phase: SwitchAuditPhase) -> Fact {
    let step = |step| Fact::new("conversation.agent_switch_step_reached").word("step", step);
    let fact = match phase {
        SwitchAuditPhase::Requested => Fact::new("conversation.agent_switch_requested"),
        SwitchAuditPhase::PriorStopped => step("prior_stopped"),
        SwitchAuditPhase::Opened => step("opened"),
        SwitchAuditPhase::Verified => step("verified"),
        SwitchAuditPhase::HistorySaved => step("history_saved"),
        SwitchAuditPhase::Applied => Fact::new("conversation.agent_switched"),
        SwitchAuditPhase::NotApplied => {
            let fact = Fact::new("conversation.agent_switch_failed");
            match request.failure_code {
                Some(code) => fact.word("failure", code.as_str()),
                None => fact,
            }
        }
    };
    fact.id("conversation", &request.conversation_id.to_string())
        .id("from", request.prior_agent.name())
        .id("to", request.requested_agent.name())
        .word("cause", request.origin.as_str())
        .id("request", &told_id(&request.request_id))
}

fn mode_fact(request: &ConversationModeRequest, phase: ConversationModeAuditPhase) -> Fact {
    let name = match (phase, request.application) {
        (ConversationModeAuditPhase::RecoveryRestored, _) => "conversation.access_change_undone",
        (ConversationModeAuditPhase::RecoveryApplied, _) => "conversation.access_change_recovered",
        (ConversationModeAuditPhase::Application, Some(ConversationModeApplication::Applied)) => {
            "conversation.access_change_taken"
        }
        (ConversationModeAuditPhase::Application, Some(ConversationModeApplication::Deferred)) => {
            "conversation.access_change_deferred"
        }
        (ConversationModeAuditPhase::Application, Some(ConversationModeApplication::Refused)) => {
            "conversation.access_change_refused"
        }
        (
            ConversationModeAuditPhase::Application,
            Some(ConversationModeApplication::Uncertain) | None,
        ) => "conversation.access_change_unconfirmed",
    };
    Fact::new(name)
        .id("conversation", &request.conversation_id.to_string())
        .word("from", request.prior.as_str())
        .word("to", request.requested.as_str())
        .id("request", &told_id(&request.request_id))
}

pub(super) async fn write_telling(
    directory: PathBuf,
    id: String,
    value: Value,
    fact: impl Into<Option<Fact>>,
) -> Result<(), ConversationError> {
    let fact = fact.into();
    nessa_telemetry::blocking(move || {
        if let (true, Some(fact)) = (commit_new(&directory, &id, &value)?, fact) {
            Run::here().raise(fact);
        }
        Ok(())
    })
    .await
    .map_err(|_| ConversationError::Audit)?
}

/// Commit `value` as the immutable record `id` in `directory`: written once,
/// and acknowledged again when the stored record agrees with it apart from
/// its times. A record that contradicts the stored one is refused.
pub(super) async fn write_once(
    directory: PathBuf,
    id: String,
    value: Value,
) -> Result<(), ConversationError> {
    nessa_telemetry::blocking(move || commit_once(&directory, &id, &value))
        .await
        .map_err(|_| ConversationError::Audit)?
}

/// Commit `value` as the immutable record `id` in `directory`.
///
/// Written once, and acknowledged again when the stored record agrees with it
/// apart from its times. A record that contradicts the stored one is refused.
/// The caller is blocked for the write; a revoke holds its rule lock across
/// this so the row and its evidence stay one step.
pub fn commit_once(directory: &Path, id: &str, value: &Value) -> Result<(), ConversationError> {
    commit_new(directory, id, value).map(|_| ())
}

pub(super) fn commit_new(
    directory: &Path,
    id: &str,
    value: &Value,
) -> Result<bool, ConversationError> {
    let destination = directory.join(format!("{id}.json"));
    if agrees(&destination, value)? {
        sync_directory(directory).map_err(|_| ConversationError::Audit)?;
        return Ok(false);
    }
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| ConversationError::Audit)?;
    serde_json::to_writer(file.as_file_mut(), value).map_err(|_| ConversationError::Audit)?;
    file.as_file_mut()
        .write_all(b"\n")
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| ConversationError::Audit)?;
    let published = file.publish(&destination);
    let new = published.is_ok();
    if let Err(error) = published {
        if error.kind() != ErrorKind::AlreadyExists || !agrees(&destination, value)? {
            return Err(ConversationError::Audit);
        }
    }
    sync_directory(directory).map_err(|_| ConversationError::Audit)?;
    Ok(new)
}
fn agrees(destination: &Path, expected: &Value) -> Result<bool, ConversationError> {
    let mut file = match open(destination, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(ConversationError::Audit),
    };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| ConversationError::Audit)?;
    if bytes.len() > 16_384 {
        return Err(ConversationError::Audit);
    }
    let mut stored: Value = serde_json::from_slice(&bytes).map_err(|_| ConversationError::Audit)?;
    let mut expected = expected.clone();
    let _ = stored
        .as_object_mut()
        .and_then(|value| value.remove("requestedAtMs"));
    let _ = expected
        .as_object_mut()
        .and_then(|value| value.remove("requestedAtMs"));
    let _ = stored
        .as_object_mut()
        .and_then(|value| value.remove("observedAtMs"));
    let _ = expected
        .as_object_mut()
        .and_then(|value| value.remove("observedAtMs"));
    if stored != expected {
        return Err(ConversationError::Audit);
    }
    Ok(true)
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{
        ConversationAgentSwitchState, ConversationModeRequestState, SwitchOrigin,
    };
    use nessa_auth::domain::{OrganizationId, PrincipalId};
    use nessa_protocol::product_contract::generated::ConversationErrorCode;
    use nessa_sdk::application::agent_execution::providers::ProviderIdentity;
    use nessa_session_view::domain::{
        ConversationApprovalMode, ConversationId, ConversationModelId,
    };
    use nessa_types::agents::AgentId;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestClock(AtomicU64);
    impl Clock for TestClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0.fetch_add(1, Ordering::SeqCst)
        }
    }

    fn request() -> ConversationModeRequest {
        ConversationModeRequest {
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000231").unwrap(),
            organization_id: OrganizationId::new("org").unwrap(),
            request_id: "mode-auto".into(),
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "panel".into(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state: ConversationModeRequestState::Pending,
            application: Some(ConversationModeApplication::Applied),
            requested_at_ms: 231,
        }
    }

    fn switch() -> ConversationAgentSwitch {
        ConversationAgentSwitch {
            conversation_id: request().conversation_id,
            organization_id: OrganizationId::new("org").unwrap(),
            request_id: "switch-1".into(),
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "panel".into(),
            origin: SwitchOrigin::SwitchAgent,
            prior_mode: ConversationApprovalMode::Ask,
            target_mode: ConversationApprovalMode::Ask,
            failure_code: Some(ConversationErrorCode::AgentUnavailable),
            prior_identity: ProviderIdentity::new("claude", "one", "1").unwrap(),
            catalog_identity: ProviderIdentity::new("codex", "two", "1").unwrap(),
            requested_identity: None,
            prior_agent: AgentId::CLAUDE,
            prior_model: ConversationModelId::new("one").unwrap(),
            requested_agent: AgentId::CODEX,
            requested_model: ConversationModelId::new("two").unwrap(),
            state: ConversationAgentSwitchState::Pending,
            requested_at_ms: 5,
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_a_switch_and_an_access_change_tell_each_step_once() {
        let root = tempfile::tempdir().unwrap();
        let audit = DurableConversationModeAudit::new(
            root.path().join("mode"),
            Arc::new(TestClock(AtomicU64::new(500))),
        )
        .unwrap();
        let answers = [
            ("taken", ConversationModeApplication::Applied),
            ("deferred", ConversationModeApplication::Deferred),
            ("refused", ConversationModeApplication::Refused),
            ("unconfirmed", ConversationModeApplication::Uncertain),
        ];

        let told = nessa_telemetry::testing::told_lines_in(async {
            for phase in [
                SwitchAuditPhase::Requested,
                SwitchAuditPhase::Requested,
                SwitchAuditPhase::Opened,
                SwitchAuditPhase::Applied,
                SwitchAuditPhase::NotApplied,
            ] {
                audit.record_switch(switch(), phase, None).await.unwrap();
            }
            for (id, application) in answers {
                let answered = ConversationModeRequest {
                    request_id: id.into(),
                    application: Some(application),
                    ..request()
                };
                audit
                    .record(answered, ConversationModeAuditPhase::Application)
                    .await
                    .unwrap();
            }
            for phase in [
                ConversationModeAuditPhase::RecoveryRestored,
                ConversationModeAuditPhase::RecoveryApplied,
            ] {
                audit.record(request(), phase).await.unwrap();
            }
        })
        .await;

        let of = "conversation=00000000-0000-4000-8000-000000000231";
        let switched = format!("{of} from=claude to=codex cause=switch_agent request=switch-1");
        let mode = format!("{of} from=ask to=auto request=");
        assert_eq!(
            told,
            [
                format!("conversation.agent_switch_requested {switched}"),
                format!("conversation.agent_switch_step_reached step=opened {switched}"),
                format!("conversation.agent_switched {switched}"),
                format!("conversation.agent_switch_failed failure=agent_unavailable {switched}"),
                format!("conversation.access_change_taken {mode}taken"),
                format!("conversation.access_change_deferred {mode}deferred"),
                format!("conversation.access_change_refused {mode}refused"),
                format!("conversation.access_change_unconfirmed {mode}unconfirmed"),
                format!("conversation.access_change_undone {mode}mode-auto"),
                format!("conversation.access_change_recovered {mode}mode-auto"),
            ]
        );
    }

    #[tokio::test]
    async fn application_evidence_is_immutable_and_recovery_has_its_own_record() {
        let root = tempfile::tempdir().unwrap();
        let audit = DurableConversationModeAudit::new(
            root.path().join("mode"),
            Arc::new(TestClock(AtomicU64::new(500))),
        )
        .unwrap();
        let first = request();
        audit
            .record(first.clone(), ConversationModeAuditPhase::Application)
            .await
            .unwrap();
        audit
            .record(first.clone(), ConversationModeAuditPhase::Application)
            .await
            .unwrap();
        audit
            .record(first.clone(), ConversationModeAuditPhase::RecoveryRestored)
            .await
            .unwrap();
        audit
            .record(first.clone(), ConversationModeAuditPhase::RecoveryApplied)
            .await
            .unwrap();
        audit
            .record(first.clone(), ConversationModeAuditPhase::RecoveryApplied)
            .await
            .unwrap();
        let records = std::fs::read_dir(root.path().join("mode"))
            .unwrap()
            .map(|entry| {
                serde_json::from_slice::<Value>(&std::fs::read(entry.unwrap().path()).unwrap())
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 3);
        assert!(records.iter().any(|record| {
            record["transition"]["phase"] == "recovery_applied"
                && record["transition"]["committedAfterRecovery"] == "auto"
                && record["transition"]["before"] == "ask"
                && record["target"]["conversationId"] == first.conversation_id.to_string()
                && record["target"]["organizationId"] == "org"
                && record["initiator"]["kind"] == "system"
                && record["initiator"]["originalPrincipalId"] == "person"
                && record["initiator"]["originalSurfaceId"] == "panel"
                && record["correlationId"] == "mode-auto"
                && record["cause"] == "unfinished_change_recovery"
        }));
        assert!(records.iter().any(|record| {
            record["target"]["organizationId"] == "org"
                && record["transition"]["before"] == "ask"
                && record["transition"]["requested"] == "auto"
                && record["transition"]["phase"] == "application"
                && record["initiator"]["principalId"] == "person"
                && record["requestedAtMs"] == 231
                && record["observedAtMs"] == 500
        }));
        assert!(records.iter().any(|record| {
            record["transition"]["phase"] == "recovery_restored"
                && record["transition"]["committedAfterRecovery"] == "ask"
                && record["initiator"]["originalPrincipalId"] == "person"
                && record["observedAtMs"] == 502
        }));
        assert!(matches!(
            audit
                .record(
                    ConversationModeRequest {
                        requested: ConversationApprovalMode::Full,
                        ..first
                    },
                    ConversationModeAuditPhase::Application,
                )
                .await,
            Err(ConversationError::Audit)
        ));
    }

    #[tokio::test]
    async fn switch_evidence_survives_replay_and_rejects_a_conflicting_restored_record() {
        use crate::application::{ConversationAgentSwitchState, SwitchOrigin};
        use nessa_protocol::product_contract::generated::ConversationErrorCode;
        use nessa_session_view::domain::ConversationModelId;
        use nessa_types::agents::AgentId;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("switch");
        let audit = DurableConversationModeAudit::new(
            dir.clone(),
            Arc::new(TestClock(AtomicU64::new(500))),
        )
        .unwrap();
        let actor = request();
        let target = ProviderIdentity::new("gateway-test", "second-model", "test").unwrap();
        let switch = ConversationAgentSwitch {
            conversation_id: actor.conversation_id,
            organization_id: actor.organization_id,
            request_id: actor.request_id,
            initiator_principal_id: actor.initiator_principal_id,
            initiator_surface_id: actor.initiator_surface_id,
            origin: SwitchOrigin::SetModelFallback,
            prior_mode: ConversationApprovalMode::Full,
            target_mode: ConversationApprovalMode::Ask,
            failure_code: Some(ConversationErrorCode::AgentSignInRequired),
            prior_identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
            catalog_identity: target.clone(),
            requested_identity: Some(target),
            prior_agent: AgentId::CLAUDE,
            prior_model: ConversationModelId::new("test").unwrap(),
            requested_agent: AgentId::CLAUDE,
            requested_model: ConversationModelId::new("second-model").unwrap(),
            state: ConversationAgentSwitchState::Pending,
            requested_at_ms: 231,
        };
        let save = || {
            audit.record_switch(
                switch.clone(),
                SwitchAuditPhase::NotApplied,
                Some(Cause::ProviderDeclined),
            )
        };
        save().await.unwrap();
        save().await.unwrap();
        let records = std::fs::read_dir(&dir)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(records.len(), 1);
        let path = records[0].path();
        let mut evidence: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            evidence["target"]["conversationId"],
            switch.conversation_id.to_string()
        );
        assert_eq!(evidence["initiator"]["principalId"], "person");
        assert_eq!(evidence["initiator"]["surfaceId"], "panel");
        assert_eq!(
            evidence["transition"]["before"],
            evidence["transition"]["after"]
        );
        assert_eq!(evidence["transition"]["requested"]["approvalMode"], "ask");
        assert_eq!(
            evidence["transition"]["failureCode"],
            "agent_sign_in_required"
        );
        assert_eq!(evidence["cause"], "set_model_fallback");
        assert_eq!(evidence["nativeFailure"], "provider_declined");
        evidence["transition"]["after"]["approvalMode"] = json!("ask");
        std::fs::write(path, serde_json::to_vec(&evidence).unwrap()).unwrap();
        assert!(matches!(save().await, Err(ConversationError::Audit)));
    }
}
