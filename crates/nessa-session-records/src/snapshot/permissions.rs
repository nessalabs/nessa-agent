use super::records::{restore_deadline, saved_deadline, SavedDeadline};
use super::tools::corrupt;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId, permissions::*, sessions::ExecutionSessionId, tools::ToolCallId,
};
use nessa_agent_ports::agent_execution::{
    executions::limits::validate_observation_id, permissions::*, sessions::storage::StorageError,
    tools::ToolReviewInput,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Actor {
    principal_id: String,
    surface_id: String,
    request_id: String,
}
impl From<&ActionContext> for Actor {
    fn from(value: &ActionContext) -> Self {
        Self {
            principal_id: value.principal_id().into(),
            surface_id: value.surface_id().into(),
            request_id: value.request_id().into(),
        }
    }
}
impl Actor {
    pub(super) fn decode(self) -> Result<ActionContext, StorageError> {
        ActionContext::new(self.principal_id, self.surface_id, self.request_id).map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    name: String,
    arguments_json: String,
}
impl From<&ToolReviewInput> for Input {
    fn from(value: &ToolReviewInput) -> Self {
        Self {
            name: value.name.clone(),
            arguments_json: value.arguments_json.clone(),
        }
    }
}
impl From<Input> for ToolReviewInput {
    fn from(value: Input) -> Self {
        Self {
            name: value.name,
            arguments_json: value.arguments_json,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Choice {
    id: String,
    label: String,
    effect: Effect,
    scope: Scope,
}
#[derive(Serialize, Deserialize)]
enum Effect {
    Allow,
    Deny,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Scope {
    Request,
    Session {
        application_id: String,
        session_id: String,
    },
    Application(String),
}
pub(super) fn choices(options: &PermissionOptions) -> Vec<Choice> {
    options
        .choices()
        .iter()
        .map(|value| Choice {
            id: value.id().as_str().into(),
            label: value.label().into(),
            effect: match value.decision().effect() {
                PermissionEffect::Allow => Effect::Allow,
                PermissionEffect::Deny => Effect::Deny,
            },
            scope: match value.decision().scope().view() {
                PermissionScopeView::Request => Scope::Request,
                PermissionScopeView::Application(id) => Scope::Application(id.as_str().into()),
                PermissionScopeView::Session {
                    application_id,
                    session_id,
                } => Scope::Session {
                    application_id: application_id.as_str().into(),
                    session_id: session_id.as_str().into(),
                },
            },
        })
        .collect()
}
pub(super) fn decode_choices(values: Vec<Choice>) -> Result<PermissionOptions, StorageError> {
    let mut options = Vec::with_capacity(values.len());
    for value in values {
        let scope = match value.scope {
            Scope::Request => PermissionScope::request(),
            Scope::Application(id) => {
                PermissionScope::application(PermissionApplicationId::new(id).map_err(corrupt)?)
            }
            Scope::Session {
                application_id,
                session_id,
            } => PermissionScope::session(
                PermissionApplicationId::new(application_id).map_err(corrupt)?,
                PermissionSessionId::new(session_id).map_err(corrupt)?,
            ),
        };
        let decision = PermissionDecision::new(
            match value.effect {
                Effect::Allow => PermissionEffect::Allow,
                Effect::Deny => PermissionEffect::Deny,
            },
            scope,
        );
        options.push(
            PermissionOption::new(
                PermissionOptionId::new(value.id).map_err(corrupt)?,
                value.label,
                decision,
            )
            .map_err(corrupt)?,
        );
    }
    let mut seen = HashSet::with_capacity(options.len());
    let decisions = options
        .iter()
        .map(PermissionOption::decision)
        .filter(|decision| seen.insert(*decision))
        .cloned()
        .collect();
    let policy = PermissionOfferPolicy::new(decisions).map_err(corrupt)?;
    PermissionOptions::new(options, &policy).map_err(corrupt)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cancellation {
    session_id: String,
    id: String,
    execution_id: String,
    tool_id: String,
    options: Vec<Choice>,
    input: Input,
    origin: Origin,
    reason: Reason,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Origin {
    Client(Actor),
    Provider,
    Runtime,
    Deadline(SavedDeadline),
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Reason {
    ProviderWithdrawal,
    SessionClosed,
    SessionFailed,
    ExecutionFinished,
    ExecutionFailed,
    DeadlineExceeded,
    EventConsumerDropped,
    SessionHandlesDropped,
    PolicyRefusal,
    Custom { code: String, explanation: String },
}
impl From<&PermissionCancellation> for Cancellation {
    fn from(value: &PermissionCancellation) -> Self {
        let reason = match value.request().state() {
            PermissionStateView::Cancelled { reason } => reason,
            _ => unreachable!("application cancellation is validated"),
        };
        Self {
            session_id: value.session_id().as_str().into(),
            id: value.request().id().as_str().into(),
            execution_id: value.request().execution_id().as_str().into(),
            tool_id: value.request().tool_id().as_str().into(),
            options: choices(value.request().options()),
            input: value.input().into(),
            origin: match value.origin() {
                CancellationOrigin::Client(actor) => Origin::Client(actor.into()),
                CancellationOrigin::Provider => Origin::Provider,
                CancellationOrigin::Runtime => Origin::Runtime,
                CancellationOrigin::Deadline(deadline) => {
                    Origin::Deadline(saved_deadline(deadline))
                }
            },
            reason: match reason.view() {
                PermissionCancellationReasonView::ProviderWithdrawal => Reason::ProviderWithdrawal,
                PermissionCancellationReasonView::SessionClosed => Reason::SessionClosed,
                PermissionCancellationReasonView::ExecutionFinished => Reason::ExecutionFinished,
                PermissionCancellationReasonView::ExecutionFailed => Reason::ExecutionFailed,
                PermissionCancellationReasonView::SessionFailed => Reason::SessionFailed,
                PermissionCancellationReasonView::DeadlineExceeded => Reason::DeadlineExceeded,
                PermissionCancellationReasonView::EventConsumerDropped => {
                    Reason::EventConsumerDropped
                }
                PermissionCancellationReasonView::SessionHandlesDropped => {
                    Reason::SessionHandlesDropped
                }
                PermissionCancellationReasonView::PolicyRefusal => Reason::PolicyRefusal,
                PermissionCancellationReasonView::Custom(reason) => Reason::Custom {
                    code: reason.code().into(),
                    explanation: reason.explanation().into(),
                },
            },
        }
    }
}
impl Cancellation {
    pub(super) fn decode(self) -> Result<PermissionCancellation, StorageError> {
        validate_observation_id(&self.id).map_err(corrupt)?;
        validate_observation_id(&self.tool_id).map_err(corrupt)?;
        let request = PermissionRequest::new(
            PermissionId::new(self.id).map_err(corrupt)?,
            ExecutionId::new(self.execution_id).map_err(corrupt)?,
            ToolCallId::new(self.tool_id).map_err(corrupt)?,
            decode_choices(self.options)?,
        );
        let reason = match self.reason {
            Reason::ProviderWithdrawal => PermissionCancellationReason::provider_withdrawal(),
            Reason::SessionClosed => PermissionCancellationReason::session_closed(),
            Reason::ExecutionFinished => PermissionCancellationReason::execution_finished(),
            Reason::ExecutionFailed => PermissionCancellationReason::execution_failed(),
            Reason::SessionFailed => PermissionCancellationReason::session_failed(),
            Reason::DeadlineExceeded => PermissionCancellationReason::deadline_exceeded(),
            Reason::EventConsumerDropped => PermissionCancellationReason::event_consumer_dropped(),
            Reason::SessionHandlesDropped => {
                PermissionCancellationReason::session_handles_dropped()
            }
            Reason::PolicyRefusal => PermissionCancellationReason::policy_refusal(),
            Reason::Custom { code, explanation } => PermissionCancellationReason::custom(
                CustomPermissionCancellationReason::restore(code, explanation).map_err(corrupt)?,
            ),
        };
        let request = request.into_cancelled(reason).map_err(corrupt)?;
        PermissionCancellation::from_record(
            ExecutionSessionId::new(self.session_id).map_err(corrupt)?,
            request,
            self.input.into(),
            match self.origin {
                Origin::Client(actor) => CancellationOrigin::Client(actor.decode()?),
                Origin::Provider => CancellationOrigin::Provider,
                Origin::Runtime => CancellationOrigin::Runtime,
                Origin::Deadline(saved) => CancellationOrigin::Deadline(
                    restore_deadline(saved)
                        .ok_or_else(|| corrupt("a deadline cancellation without its deadline"))?,
                ),
            },
        )
        .map_err(corrupt)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum AnsweredBasis {
    Person,
    Rule {
        rule_id: String,
    },
    Mode,
    Hook {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    Deadline,
}

impl From<&PermissionAnswerBasis> for AnsweredBasis {
    fn from(basis: &PermissionAnswerBasis) -> Self {
        match basis {
            PermissionAnswerBasis::Person => Self::Person,
            PermissionAnswerBasis::Rule { rule_id } => Self::Rule {
                rule_id: (**rule_id).to_owned(),
            },
            PermissionAnswerBasis::Mode => Self::Mode,
            PermissionAnswerBasis::Hook { index } => Self::Hook { index: *index },
            PermissionAnswerBasis::Deadline => Self::Deadline,
        }
    }
}

impl AnsweredBasis {
    pub(super) fn decode(self) -> Result<PermissionAnswerBasis, StorageError> {
        Ok(match self {
            Self::Person => PermissionAnswerBasis::Person,
            Self::Rule { rule_id } => {
                if rule_id.trim().is_empty() || rule_id.len() > ActionContext::MAX_IDENTITY_BYTES {
                    return Err(corrupt("invalid answered permission rule ID"));
                }
                PermissionAnswerBasis::Rule {
                    rule_id: rule_id.into_boxed_str(),
                }
            }
            Self::Mode => PermissionAnswerBasis::Mode,
            Self::Hook { index } => PermissionAnswerBasis::Hook { index },
            Self::Deadline => PermissionAnswerBasis::Deadline,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
    use nessa_agent_ports::agent_execution::executions::ExecutionController;
    use std::time::Duration;

    #[test]
    fn a_deadline_cancellation_keeps_its_deadline_through_storage() {
        let execution = ExecutionId::new("execution").unwrap();
        let permission = PermissionId::new("1").unwrap();
        let deadline = PermissionReviewDeadline::new(
            PermissionToolClass::Other,
            Duration::from_secs(30),
            PermissionEffect::Deny,
            STANDARD_DENY_REASON,
        )
        .unwrap()
        .stopping();
        let options = PermissionOptions::new(
            vec![PermissionOption::new(
                PermissionOptionId::new("allow").unwrap(),
                "Allow",
                PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
            )
            .unwrap()],
            &PermissionOfferPolicy::once_only(),
        )
        .unwrap();
        let mut controller = ExecutionController::new(ExecutionSessionId::new("session").unwrap());
        controller.begin_execution(execution.clone()).unwrap();
        controller
            .request_permission(
                &execution,
                permission.clone(),
                ToolCallUpdate::new(
                    ToolCallId::new("tool").unwrap(),
                    None,
                    None,
                    None,
                    None,
                    None,
                ),
                ToolReviewInput {
                    name: "Write".into(),
                    arguments_json: "{}".into(),
                },
                options,
                Some(deadline.clone().promise(1_700_000_030_000).unwrap()),
            )
            .unwrap();
        let cancelled = controller
            .cancel_deadline(&execution, &permission, deadline.clone())
            .unwrap()
            .unwrap();

        let saved = serde_json::to_string(&Cancellation::from(&cancelled)).unwrap();
        let restored = serde_json::from_str::<Cancellation>(&saved)
            .unwrap()
            .decode()
            .unwrap();
        assert_eq!(restored.origin(), &CancellationOrigin::Deadline(deadline));

        let unreadable = saved.replace("\"wait_ms\":30000", "\"wait_ms\":0");
        assert_ne!(unreadable, saved);
        assert!(matches!(
            serde_json::from_str::<Cancellation>(&unreadable)
                .unwrap()
                .decode(),
            Err(StorageError::Corrupt(_))
        ));
    }

    #[test]
    fn permission_answered_and_tool_outcome_fields_round_trip_without_schema_bump() {
        use crate::snapshot::{
            records::{CancellationContext, Event},
            tools::Tool,
        };
        use nessa_agent_domain::agent_execution::tools::{ToolKind, ToolOutcomeClass, ToolStatus};
        use nessa_agent_ports::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};

        assert_eq!(StorageError::SCHEMA_VERSION, 7);

        let execution = ExecutionId::new("turn-1").unwrap();
        for basis in [
            PermissionAnswerBasis::Person,
            PermissionAnswerBasis::Rule {
                rule_id: "rule-allow-read".into(),
            },
            PermissionAnswerBasis::Mode,
            PermissionAnswerBasis::Hook { index: Some(2) },
            PermissionAnswerBasis::Hook { index: None },
            PermissionAnswerBasis::Deadline,
        ] {
            let event = ExecutionEvent::new(
                execution.clone(),
                ExecutionUpdate::PermissionAnswered {
                    id: PermissionId::new("perm-1").unwrap(),
                    tool_id: ToolCallId::new("call-1").unwrap(),
                    effect: PermissionEffect::Allow,
                    basis,
                },
            )
            .stamped_at_arrival(1_700_000_005_000);
            let encoded = serde_json::to_string(&Event::from(&event)).unwrap();
            let decoded = serde_json::from_str::<Event>(&encoded)
                .unwrap()
                .decode(CancellationContext::Checkpoint, &execution)
                .unwrap();
            assert_eq!(decoded, event);
        }

        for outcome in [
            ToolOutcomeClass::Ok,
            ToolOutcomeClass::DeniedByPerson,
            ToolOutcomeClass::DeniedByPolicy,
            ToolOutcomeClass::CancelledByStop,
            ToolOutcomeClass::TimedOut,
            ToolOutcomeClass::NonZeroExit { code: 127 },
            ToolOutcomeClass::McpTransportFailure,
            ToolOutcomeClass::ProviderToolError,
        ] {
            let update = ToolCallUpdate::new(
                ToolCallId::new("call-1").unwrap(),
                Some("Run command".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Completed),
                None,
                None,
            )
            .with_tool_name("exec_command")
            .with_outcome_class(outcome)
            .with_target_fingerprint("0123456789abcdef");
            let saved = serde_json::to_string(&Tool::from(&update)).unwrap();
            let restored = serde_json::from_str::<Tool>(&saved)
                .unwrap()
                .decode()
                .unwrap();
            assert_eq!(restored, update);
        }

        let secret_fingerprint = serde_json::json!({
            "id": "call-1",
            "title": null,
            "kind": "Execute",
            "status": "Failed",
            "locations": null,
            "content": null,
            "tool_name": "exec_command",
            "target_fingerprint": "raw-secret-token"
        });
        assert!(matches!(
            serde_json::from_value::<Tool>(secret_fingerprint)
                .unwrap()
                .decode(),
            Err(StorageError::Corrupt(_))
        ));
    }
}
