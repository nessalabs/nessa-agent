use std::{error::Error, fmt};

/// Why two limits do not go together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenLimitsError {
    /// No room for input.
    ZeroContextWindow,
    /// No room for an answer.
    ZeroOutput,
    /// The answer may be longer than the whole context window.
    OutputExceedsContext {
        /// The whole window.
        context_window: u32,
        /// The room for an answer.
        output: u32,
    },
}
impl fmt::Display for TokenLimitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroContextWindow => write!(f, "maximum context window: must be positive"),
            Self::ZeroOutput => write!(f, "maximum output: must be positive"),
            Self::OutputExceedsContext {
                context_window,
                output,
            } => write!(
                f,
                "maximum output {output} exceeds maximum context window {context_window}"
            ),
        }
    }
}
impl Error for TokenLimitsError {}

/// Positive token ceilings with output bounded by the context window.
/// Model metadata uses published ceilings; effective capabilities use validated
/// execution limits. The owner determines which window this value describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenLimits {
    max_context_window: u32,
    max_output: u32,
}
impl TokenLimits {
    /// Limits of `max_context_window` tokens in all and `max_output` for an answer.
    pub fn new(max_context_window: u32, max_output: u32) -> Result<Self, TokenLimitsError> {
        if max_context_window == 0 {
            return Err(TokenLimitsError::ZeroContextWindow);
        }
        if max_output == 0 {
            return Err(TokenLimitsError::ZeroOutput);
        }
        if max_output > max_context_window {
            return Err(TokenLimitsError::OutputExceedsContext {
                context_window: max_context_window,
                output: max_output,
            });
        }
        Ok(Self {
            max_context_window,
            max_output,
        })
    }
    /// The most input tokens that leave room for an answer of `reserved` tokens.
    /// `None` when the model writes no such answer, or no input would fit beside it.
    pub fn input_beside(self, reserved: u32) -> Option<u32> {
        (reserved <= self.max_output && reserved < self.max_context_window)
            .then(|| self.max_context_window - reserved)
    }
    /// Percentage of this instance's maximum context window occupied by the supplied tokens.
    pub fn context_usage_percent(self, used_tokens: u64) -> f64 {
        used_tokens as f64 / f64::from(self.max_context_window) * 100.0
    }

    /// The most tokens a turn may hold, its answer included.
    pub fn max_context_window(self) -> u32 {
        self.max_context_window
    }
    /// The most tokens an answer may have.
    pub fn max_output(self) -> u32 {
        self.max_output
    }
}
