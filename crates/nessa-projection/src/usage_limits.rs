use nessa_agent_ports::agent_execution::{
    agents::{AgentError, UsageLimit, UsageLimitRecovery},
    sessions::InvocationRecord,
};
use nessa_session_view::view::{
    ConversationUsageLimit, ConversationUsageLimitProvider, ConversationUsageLimitRecovery,
};

pub(super) fn usage_limit_refusal(record: &InvocationRecord) -> Option<&UsageLimit> {
    let error = match record.provider_report.as_ref() {
        Some(report) => report.provider_result()?.as_ref().err()?,
        None => record.result.as_ref()?.as_ref().err()?,
    };
    error.usage_limit()
}

pub(super) fn usage_limit_independent_failure(record: &InvocationRecord) -> bool {
    if usage_limit_refusal(record).is_none() {
        return false;
    }
    let saved = record
        .result
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .is_some_and(distinct_from_usage_limit);
    let reported = record
        .provider_report
        .as_ref()
        .and_then(|report| report.clone().into_result().err())
        .as_ref()
        .is_some_and(distinct_from_usage_limit);
    saved || reported
}

pub(super) fn distinct_from_usage_limit(error: &AgentError) -> bool {
    match error {
        AgentError::UsageLimitReached(_) => false,
        AgentError::ExecutionObservation {
            error,
            execution_result,
        } => match execution_result.as_deref() {
            Some(Ok(_)) => true,
            Some(Err(failed)) => {
                distinct_from_usage_limit(error) || distinct_from_usage_limit(failed)
            }
            None => distinct_from_usage_limit(error),
        },
        AgentError::MultipleOperationFailures {
            first_error,
            subsequent_error,
        } => distinct_from_usage_limit(first_error) || distinct_from_usage_limit(subsequent_error),
        AgentError::OperationAndCleanupFailure {
            operation_error,
            cleanup_error,
        } => distinct_from_usage_limit(operation_error) || distinct_from_usage_limit(cleanup_error),
        _ => true,
    }
}

pub(super) fn published_usage_limit(record: &InvocationRecord) -> Option<ConversationUsageLimit> {
    Some(conversation_usage_limit(usage_limit_refusal(record)?))
}

pub(super) fn conversation_usage_limit(limit: &UsageLimit) -> ConversationUsageLimit {
    ConversationUsageLimit {
        provider: ConversationUsageLimitProvider(limit.provider().agent()),
        recovery: match limit.recovery() {
            UsageLimitRecovery::TimedReset => ConversationUsageLimitRecovery::TimedReset,
            UsageLimitRecovery::UserAction => ConversationUsageLimitRecovery::UserAction,
            UsageLimitRecovery::Unknown => ConversationUsageLimitRecovery::Unknown,
        },
        resets_at_ms: limit.resets_at_ms(),
        auto_resuming: None,
        plan_name: limit.plan().map(|plan| plan.name().to_owned()),
        upgrade_url: limit
            .plan()
            .and_then(|plan| plan.upgrade_url())
            .map(str::to_owned),
    }
}
