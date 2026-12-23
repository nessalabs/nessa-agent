use super::audit_mapping::{
    cancellation_reason, execution_outcome, launch_cause, question_cancellation, question_refusal,
    review_decline,
};
use super::evidence_record::told_id;
use nessa_sdk::{
    application::agent_execution::{
        executions::{
            ConfigurationControlRecord, ConfigurationControlRequest, ConfigurationControlStage,
            LateProviderResultRecord, NativeHooksLaunchRecord, QueueOrderRecord,
            SessionClosureRecord, UntestedVersionLaunchRecord,
        },
        permissions::{
            ApprovalBasis, PermissionAnswerDelivery, PermissionAnswerRecord,
            PermissionCancellation, QuestionAnswerRecord, QuestionRefusalRecord,
            ReviewDeclineRecord,
        },
    },
    domain::agent_execution::{
        permissions::{PermissionEffect, PermissionStateView},
        questions::QuestionResponse,
    },
};
use nessa_telemetry::Fact;

struct Names {
    decided: &'static str,
    given: &'static str,
    not_given: &'static str,
}

fn at(delivery: &PermissionAnswerDelivery, names: Names) -> Fact {
    Fact::new(match delivery {
        PermissionAnswerDelivery::Selected => names.decided,
        PermissionAnswerDelivery::Written => names.given,
        PermissionAnswerDelivery::Failed(_) => names.not_given,
    })
}

pub(super) fn ask_answered(record: &PermissionAnswerRecord) -> Fact {
    let resolution = record.resolution();
    let request = resolution.request();
    let fact = at(
        record.delivery(),
        Names {
            decided: "ask.answered",
            given: "ask.answer_given",
            not_given: "ask.answer_not_given",
        },
    );
    let fact = match request.state() {
        PermissionStateView::Answered { decision, .. } => fact.word(
            "answer",
            match decision.effect() {
                PermissionEffect::Allow => "allow",
                PermissionEffect::Deny => "deny",
            },
        ),
        PermissionStateView::Pending | PermissionStateView::Cancelled { .. } => fact,
    };
    let by = match resolution.attribution().basis() {
        ApprovalBasis::Explicit => "person",
        ApprovalBasis::Mode(_) => "access",
        ApprovalBasis::Rule(_) => "rule",
        ApprovalBasis::Deadline(_) => "deadline",
        ApprovalBasis::Hook(_) => "hook",
    };
    fact.word("by", by)
        .id("ask", &told_id(request.id().as_str()))
}

pub(super) fn ask_withdrawn(record: &PermissionCancellation) -> Fact {
    let request = record.request();
    let fact = Fact::new("ask.withdrawn").id("ask", &told_id(request.id().as_str()));
    match request.state() {
        PermissionStateView::Cancelled { reason } => {
            fact.word("cause", cancellation_reason(reason))
        }
        PermissionStateView::Pending | PermissionStateView::Answered { .. } => fact,
    }
}

pub(super) fn ask_not_shown(record: &ReviewDeclineRecord) -> Fact {
    at(
        record.delivery(),
        Names {
            decided: "ask.not_shown",
            given: "ask.refusal_given",
            not_given: "ask.refusal_not_given",
        },
    )
    .word("cause", review_decline(record.decline().reason()))
    .id("ask", &told_id(record.id().as_str()))
}

pub(super) fn question_answered(record: &QuestionAnswerRecord) -> Fact {
    let fact = at(
        record.delivery(),
        Names {
            decided: "question.ended",
            given: "question.end_given",
            not_given: "question.end_not_given",
        },
    );
    let fact = match record.response() {
        QuestionResponse::Answered(_) => fact.word("outcome", "answered"),
        QuestionResponse::Declined => fact.word("outcome", "declined"),
        QuestionResponse::Cancelled(cause) => fact
            .word("outcome", "withdrawn")
            .word("cause", question_cancellation(*cause)),
    };
    fact.id("question", &told_id(record.question_id().as_str()))
}

pub(super) fn question_not_shown(record: &QuestionRefusalRecord) -> Fact {
    at(
        record.delivery(),
        Names {
            decided: "question.not_shown",
            given: "question.refusal_given",
            not_given: "question.refusal_not_given",
        },
    )
    .word("cause", question_refusal(record.reason()))
    .id("question", &told_id(record.id().as_str()))
}

pub(super) fn agent_closed(record: &SessionClosureRecord) -> Fact {
    Fact::new("conversation.agent_closed")
        .word("cause", cancellation_reason(record.closure().reason()))
}

pub(super) fn late_result(record: &LateProviderResultRecord) -> Fact {
    let outcome = record.result().as_ref().map_or("failed", execution_outcome);
    Fact::new("turn.result_came_late").word("outcome", outcome)
}

pub(super) fn queue_reordered(record: &QueueOrderRecord) -> Fact {
    Fact::new("conversation.queue_reorder_requested")
        .id("conversation", record.session_id().as_str())
        .id("request", &told_id(record.actor().request_id()))
}

pub(super) fn configuration_changed(record: &ConfigurationControlRecord) -> Option<Fact> {
    match record.request() {
        ConfigurationControlRequest::Model(_) => {}
        ConfigurationControlRequest::ApprovalMode(_) => return None,
    }
    let name = match record.stage() {
        ConfigurationControlStage::Requested => "conversation.model_change_requested",
        ConfigurationControlStage::Acknowledged => "conversation.model_change_taken",
        ConfigurationControlStage::Applied => "conversation.model_changed",
        ConfigurationControlStage::Refused => "conversation.model_change_refused",
        ConfigurationControlStage::Failed => "conversation.model_change_failed",
    };
    let fact = Fact::new(name).id("conversation", record.session_id().as_str());
    Some(fact.id("request", &told_id(record.actor().request_id())))
}

pub(super) fn launched(record: &NativeHooksLaunchRecord) -> Fact {
    Fact::new("agent.launching")
        .word("agent", record.harness())
        .word("hooks", if record.allowed() { "on" } else { "off" })
        .word("cause", launch_cause(record.cause()))
        .id_some("conversation", record.session_id())
}

pub(super) fn untested_version(record: &UntestedVersionLaunchRecord) -> Fact {
    Fact::new("agent.launching_untested_version")
        .id("agent", record.agent())
        .word("cause", launch_cause(record.cause()))
        .id_some("conversation", record.session_id())
}
