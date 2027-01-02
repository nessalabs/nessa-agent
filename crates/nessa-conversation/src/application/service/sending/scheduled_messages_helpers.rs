use super::{ContinuationCause, Initiation, Initiator, ScheduleSettlement, ToolChecking};
use crate::application::ConversationError;
use nessa_agent_ports::agent_execution::commands::MutationFailure;

pub(super) fn settled_outcome(
    error: &MutationFailure<ConversationError>,
) -> Option<(ScheduleSettlement, &'static str)> {
    if matches!(error, MutationFailure::Interrupted(_)) {
        return Some((
            ScheduleSettlement::Unconfirmed,
            ContinuationCause::SubmissionInterrupted.as_str(),
        ));
    }
    let MutationFailure::Target(error) = error else {
        return None;
    };
    match error.cause() {
        ConversationError::Deleted => Some((ScheduleSettlement::Refused, "deleted")),
        ConversationError::NotFound => Some((ScheduleSettlement::Refused, "not_found")),
        ConversationError::Revoked | ConversationError::RevokedAfterSave => {
            Some((ScheduleSettlement::Refused, "revoked"))
        }
        ConversationError::UnavailableAfterSave => {
            Some((ScheduleSettlement::Refused, "unavailable"))
        }
        ConversationError::ModelNotOfferedByProvider => {
            Some((ScheduleSettlement::Refused, "model_not_offered_by_provider"))
        }
        _ => None,
    }
}

pub fn initiation_fields(initiation: &Initiation) -> (String, Option<String>, Option<u64>, bool) {
    match initiation.initiator() {
        Initiator::Owner => ("owner".into(), None, None, false),
        Initiator::Grant(grant) => (
            "grant".into(),
            Some(grant.grant().to_owned()),
            Some(grant.policy_revision()),
            initiation.tools() == ToolChecking::Checked,
        ),
        Initiator::Shared(person) => (
            "shared".into(),
            Some(person.person().to_owned()),
            None,
            true,
        ),
        Initiator::Agent(_) => ("agent".into(), None, None, false),
    }
}
