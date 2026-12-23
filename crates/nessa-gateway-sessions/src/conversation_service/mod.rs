mod permission_rules;
mod reply_styles;
mod upkeep;
mod voice;

use nessa_conversation::application::{error_code, refusal_causes, ConversationError};
use nessa_protocol::product_contract::generated::ConversationErrorCode;

pub use permission_rules::CatalogRules;
pub use reply_styles::ServiceReplyStyles;
pub use upkeep::ServiceUpkeep;
pub use voice::ServiceDecisions;

pub(crate) fn told(method: &'static str, error: &ConversationError) -> ConversationErrorCode {
    let code = error_code(error);
    tracing::warn!(
        method,
        code = code.as_str(),
        causes = %refusal_causes(error),
        "conversation command refusal causes",
    );
    code
}
