use nessa_product_values::limits::MAX_MCP_MESSAGE_BYTES;
use std::time::Duration;

const MAX_TOLD_BYTES: usize = 8192;

#[derive(Clone, Copy)]
pub struct ConversationLimits {
    pub max_conversations: usize,
    pub max_input_bytes: usize,
    pub park_after: Option<Duration>,
}
impl ConversationLimits {
    pub(in crate::application) fn told_bytes(&self) -> usize {
        self.max_input_bytes.min(MAX_TOLD_BYTES)
    }

    pub(in crate::application) fn past_input_bound(&self, text: &str) -> bool {
        text.len() > self.max_input_bytes
    }
}
impl Default for ConversationLimits {
    fn default() -> Self {
        Self {
            max_conversations: 32,
            max_input_bytes: MAX_MCP_MESSAGE_BYTES,
            park_after: None,
        }
    }
}
