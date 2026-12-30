#![deny(missing_docs)]

use super::PromptText;
use crate::agent_execution::{executions::ExecutionId, ExecutionError};

/// One message the person wrote in the conversation an agent sends from,
/// copied by the host so the agent can pass it on and not change it.
///
/// It travels only with an agent's message, whose verified source already
/// names the conversation; this names the turn in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonWords {
    turn: ExecutionId,
    text: PromptText,
}
impl PersonWords {
    /// Most UTF-8 bytes of one copied message: what a sent message may hold.
    pub const MAX_TEXT_BYTES: usize = 48 * 1024;

    /// The words `text`, written in `turn`.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::ValueTooLong`] past [`Self::MAX_TEXT_BYTES`]. Words
    /// too long are refused and never cut, since they are given as exact.
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::executions::ExecutionId;
    /// use nessa_agent_domain::agent_execution::prompts::{PersonWords, PromptText};
    ///
    /// let turn = ExecutionId::new("turn-1")?;
    /// let words = PersonWords::new(turn, PromptText::new("Keep the old names")?)?;
    /// assert_eq!(words.text(), "Keep the old names");
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(turn: ExecutionId, text: PromptText) -> Result<Self, ExecutionError> {
        if text.as_str().len() > Self::MAX_TEXT_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "person's words",
                max_bytes: Self::MAX_TEXT_BYTES,
            });
        }
        Ok(Self { turn, text })
    }
    /// The turn the person wrote them in.
    pub fn turn(&self) -> &ExecutionId {
        &self.turn
    }
    /// The words, exactly as written.
    pub fn text(&self) -> &str {
        self.text.as_str()
    }
    /// Variable bytes retained with a message.
    pub fn payload_bytes(&self) -> usize {
        self.turn
            .as_str()
            .len()
            .saturating_add(self.text.as_str().len())
    }
}
