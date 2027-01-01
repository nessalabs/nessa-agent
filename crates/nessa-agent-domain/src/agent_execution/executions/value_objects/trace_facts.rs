//! Pure trace fact value objects describing turn, model, tool, and permission events.
#![deny(missing_docs)]

/// Who the turn's spans name, taken from the binding that is already running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnIdentity {
    /// Conversation identifier.
    pub conversation_id: String,
    /// Execution identifier.
    pub execution_id: String,
    /// GenAI provider name (`anthropic`, `openai`).
    pub provider_name: String,
    /// Harness name (`claude`, `codex`).
    pub agent_name: String,
    /// Selected model identifier.
    pub model: String,
    /// Launch choice for the harness's own hooks, when applicable.
    pub native_hooks: Option<bool>,
}

impl TurnIdentity {
    /// Identity of one turn.
    pub fn new(
        conversation_id: impl Into<String>,
        execution_id: impl Into<String>,
        provider_name: impl Into<String>,
        agent_name: impl Into<String>,
        model: impl Into<String>,
        native_hooks: Option<bool>,
    ) -> Self {
        Self {
            conversation_id: conversation_id.into(),
            execution_id: execution_id.into(),
            provider_name: provider_name.into(),
            agent_name: agent_name.into(),
            model: model.into(),
            native_hooks,
        }
    }
}

/// Which channel a model chunk belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelChannel {
    /// Text the transcript shows.
    Text,
    /// Provider reasoning. It is not copied onto a span.
    Thought,
}

/// How far a tool call has moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolProgress {
    /// Announced or still running.
    Running,
    /// The harness reported success.
    Completed,
    /// The harness reported failure.
    Failed,
}

/// One tool observation, already translated by the harness profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolFact {
    /// Tool call identifier.
    pub id: String,
    /// Tool name or category label.
    pub name: String,
    /// `function` or `extension`.
    pub tool_type: String,
    /// Tool progress stage.
    pub progress: ToolProgress,
    /// Encoded arguments when content capture is enabled.
    pub arguments: Option<String>,
    /// Tool result text when content capture is enabled.
    pub result: Option<String>,
    /// Whether `name` is a category label rather than a provider tool name.
    pub category_name: bool,
}

impl ToolFact {
    /// A tool call the profile has already named.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        tool_type: impl Into<String>,
        progress: ToolProgress,
        arguments: Option<String>,
        result: Option<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tool_type: tool_type.into(),
            progress,
            arguments,
            result,
            category_name: false,
        }
    }

    /// `name` is a category label rather than the provider's own tool name.
    pub fn with_category_name(mut self, category_name: bool) -> Self {
        self.category_name = category_name;
        self
    }
}

/// A permission fact already produced for a tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PermissionFact {
    /// A review is waiting.
    Requested {
        /// Review identity.
        id: String,
        /// Tool call the review is about.
        tool_id: String,
        /// Tool name the review carried.
        tool_name: String,
        /// Arguments, dropped unless content capture is on.
        arguments: Option<String>,
        /// `function`, or `extension` when the review already names an MCP tool.
        tool_type: String,
        /// Whether `tool_name` is a category label rather than the provider's name.
        category_name: bool,
    },
    /// Someone answered the review.
    Answered {
        /// Review identity.
        id: String,
        /// Tool call the review is about.
        tool_id: String,
        /// `allow` or `deny`.
        effect: String,
        /// Who answered: `person`, `rule`, `mode`, `hook`, `deadline`, `provider`, or `runtime`.
        decider: String,
    },
    /// The review was withdrawn.
    Cancelled {
        /// Review identity.
        id: String,
        /// Tool call the review is about.
        tool_id: String,
        /// Who withdrew it.
        decider: String,
    },
    /// The review never became a choice.
    Declined {
        /// Review identity.
        id: String,
        /// Tool name, when the decline carried one.
        tool_name: Option<String>,
    },
    /// The deadline answered because nobody did.
    Deadline {
        /// Review identity.
        id: String,
        /// The effect the deadline selected.
        effect: String,
    },
}

/// Why a turn or a model call stopped, as the harness reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishReason {
    /// The harness finished the turn (`end_turn`).
    Stop,
    /// The harness hit an output limit (`max_tokens`).
    Length,
    /// The harness hit its request limit.
    RequestLimit,
    /// The harness refused the turn.
    Refused,
    /// The turn was cancelled.
    Cancelled,
    /// The turn ended in an error: the provider answered with one, or its program is gone.
    Failed,
    /// The model asked for a tool, so this model span ends.
    ToolCalls,
}

impl FinishReason {
    /// The finish-reason string stored on the span.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Length => "length",
            Self::RequestLimit => "max_turn_requests",
            Self::Refused => "refusal",
            Self::Cancelled => "cancelled",
            Self::Failed => "error",
            Self::ToolCalls => "tool_calls",
        }
    }

    /// The error type string stored on the span when abnormal, or `None` for normal stops.
    #[doc(hidden)]
    pub fn error_type(self) -> Option<&'static str> {
        match self {
            Self::Stop | Self::ToolCalls => None,
            Self::Length => Some("output_limit"),
            Self::RequestLimit => Some("request_limit"),
            Self::Refused => Some("refused"),
            Self::Cancelled => Some("cancelled"),
            Self::Failed => Some("turn_failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_identity_tool_fact_and_finish_reason_cover_all_variants() {
        let id = TurnIdentity::new(
            "conv-1",
            "exec-1",
            "anthropic",
            "claude",
            "opus",
            Some(true),
        );
        assert_eq!(id.conversation_id, "conv-1");
        assert_eq!(id.execution_id, "exec-1");
        assert_eq!(id.provider_name, "anthropic");
        assert_eq!(id.agent_name, "claude");
        assert_eq!(id.model, "opus");
        assert_eq!(id.native_hooks, Some(true));

        let _channels = [ModelChannel::Text, ModelChannel::Thought];
        let fact = ToolFact::new(
            "t-1",
            "Read",
            "function",
            ToolProgress::Completed,
            Some("{}".into()),
            Some("ok".into()),
        )
        .with_category_name(true);
        assert!(fact.category_name);
        assert_eq!(fact.progress, ToolProgress::Completed);
        let _other_progress = [ToolProgress::Running, ToolProgress::Failed];

        let _perms = [
            PermissionFact::Requested {
                id: "p1".into(),
                tool_id: "t1".into(),
                tool_name: "bash".into(),
                arguments: None,
                tool_type: "function".into(),
                category_name: false,
            },
            PermissionFact::Answered {
                id: "p1".into(),
                tool_id: "t1".into(),
                effect: "allow".into(),
                decider: "person".into(),
            },
            PermissionFact::Cancelled {
                id: "p2".into(),
                tool_id: "t2".into(),
                decider: "stop".into(),
            },
            PermissionFact::Declined {
                id: "p3".into(),
                tool_name: Some("write".into()),
            },
            PermissionFact::Deadline {
                id: "p4".into(),
                effect: "deny".into(),
            },
        ];

        assert_eq!(FinishReason::Stop.as_str(), "stop");
        assert_eq!(FinishReason::Stop.error_type(), None);
        assert_eq!(FinishReason::ToolCalls.as_str(), "tool_calls");
        assert_eq!(FinishReason::ToolCalls.error_type(), None);
        assert_eq!(FinishReason::Length.as_str(), "length");
        assert_eq!(FinishReason::Length.error_type(), Some("output_limit"));
        assert_eq!(FinishReason::RequestLimit.as_str(), "max_turn_requests");
        assert_eq!(
            FinishReason::RequestLimit.error_type(),
            Some("request_limit")
        );
        assert_eq!(FinishReason::Refused.as_str(), "refusal");
        assert_eq!(FinishReason::Refused.error_type(), Some("refused"));
        assert_eq!(FinishReason::Cancelled.as_str(), "cancelled");
        assert_eq!(FinishReason::Cancelled.error_type(), Some("cancelled"));
        assert_eq!(FinishReason::Failed.as_str(), "error");
        assert_eq!(FinishReason::Failed.error_type(), Some("turn_failed"));
    }
}
