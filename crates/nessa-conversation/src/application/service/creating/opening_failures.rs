use nessa_agent_engine::handles::StartFault;
use nessa_session_view::domain::ConversationId;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::application) struct OpeningFailureReport {
    pub(in crate::application) message: &'static str,
    pub(in crate::application) phase: Option<&'static str>,
    pub(in crate::application) session: Option<&'static str>,
}

pub(in crate::application) fn opening_failure_report(error: &StartFault) -> OpeningFailureReport {
    match error {
        StartFault::TookTooLong(step) => OpeningFailureReport {
            message: "agent startup exceeded its budget",
            phase: Some(step.as_str()),
            session: Some(step.context().as_str()),
        },
        _ => OpeningFailureReport {
            message: "conversation agent opening failed",
            phase: None,
            session: None,
        },
    }
}

pub(in crate::application) fn report_opening_failure(id: &ConversationId, error: &StartFault) {
    let report = opening_failure_report(error);
    tracing::error!(
        conversation_id = %id,
        phase = report.phase,
        session = report.session,
        %error,
        "{}",
        report.message
    );
}

#[cfg(test)]
#[path = "../../../../tests/conversation/opening_diagnostics.rs"]
mod opening_diagnostics_tests;
