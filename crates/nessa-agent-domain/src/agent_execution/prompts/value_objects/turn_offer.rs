#![deny(missing_docs)]

use crate::agent_execution::ExecutionError;

/// What the host lets the agent use during one turn and not in every turn,
/// said to the agent in a few sentences, with what the person had before them
/// from the host when they asked.
///
/// It is about the moment the turn is given: the host is asked for it then,
/// and it is never saved with the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOffer(Box<str>);
impl TurnOffer {
    /// Most UTF-8 bytes of one offer.
    pub const MAX_BYTES: usize = 4_096;

    /// The offer that says `text`, on one line: a control character becomes a
    /// space.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::EmptyValue`] for a blank text;
    /// [`ExecutionError::ValueTooLong`] past [`Self::MAX_BYTES`].
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::prompts::TurnOffer;
    ///
    /// let offer = TurnOffer::new("In this turn you can point on the screen.")?;
    /// assert_eq!(offer.text(), "In this turn you can point on the screen.");
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(text: &str) -> Result<Self, ExecutionError> {
        if text.trim().is_empty() {
            return Err(ExecutionError::EmptyValue("turn offer"));
        }
        if text.len() > Self::MAX_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "turn offer",
                max_bytes: Self::MAX_BYTES,
            });
        }
        let line = |letter: char| if letter.is_control() { ' ' } else { letter };
        Ok(Self(text.chars().map(line).collect()))
    }
    /// What the agent is told.
    pub fn text(&self) -> &str {
        &self.0
    }
}
