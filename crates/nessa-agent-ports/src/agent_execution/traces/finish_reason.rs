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

    pub(super) fn error_type(self) -> Option<&'static str> {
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
