#![deny(missing_docs)]

use crate::agent_execution::ExecutionError;

/// One confirmed project rule injected ahead of a turn's prompt text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectRuleContext {
    id: Box<str>,
    rev: u64,
    text: Box<str>,
}

impl ProjectRuleContext {
    /// Maximum UTF-8 byte length of a rule identifier.
    pub const MAX_ID_BYTES: usize = 64;

    /// Maximum UTF-8 byte length of a rule statement.
    pub const MAX_TEXT_BYTES: usize = 240;

    /// Construct a validated confirmed-rule context item (`rev >= 1`, bounded non-blank `id` and `text`).
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::EmptyValue`] for blank `id` or `text`,
    /// [`ExecutionError::InvalidProjectRule`] for control characters or `rev == 0`, or
    /// [`ExecutionError::ValueTooLong`] past [`Self::MAX_ID_BYTES`] or [`Self::MAX_TEXT_BYTES`].
    pub fn new(
        id: impl Into<String>,
        rev: u64,
        text: impl Into<String>,
    ) -> Result<Self, ExecutionError> {
        let id = id.into();
        let text = text.into();
        let trimmed_id = id.trim();
        if trimmed_id.is_empty() {
            return Err(ExecutionError::EmptyValue("project rule id"));
        }
        if trimmed_id.len() > Self::MAX_ID_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "project rule id",
                max_bytes: Self::MAX_ID_BYTES,
            });
        }
        if trimmed_id.chars().any(char::is_control) {
            return Err(ExecutionError::InvalidProjectRule("project rule id"));
        }
        if rev == 0 {
            return Err(ExecutionError::InvalidProjectRule("project rule revision"));
        }
        let trimmed_text = text.trim();
        if trimmed_text.is_empty() {
            return Err(ExecutionError::EmptyValue("project rule text"));
        }
        if trimmed_text.len() > Self::MAX_TEXT_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "project rule text",
                max_bytes: Self::MAX_TEXT_BYTES,
            });
        }
        if trimmed_text.chars().any(char::is_control) {
            return Err(ExecutionError::InvalidProjectRule("project rule text"));
        }
        Ok(Self {
            id: trimmed_id.into(),
            rev,
            text: trimmed_text.into(),
        })
    }

    /// Stable identifier of the confirmed project rule.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Monotonic confirmed revision (`>= 1`).
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Confirmed rule statement.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Heap bytes owned by this rule context for retained-memory accounting.
    #[doc(hidden)]
    pub fn payload_bytes(&self) -> usize {
        self.id.len().saturating_add(self.text.len())
    }
}
