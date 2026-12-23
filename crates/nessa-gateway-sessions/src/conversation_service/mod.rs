mod decisions;
mod permission_rules;
mod project_rules;
mod reply_styles;
mod running;
mod upkeep;
mod voice;

use nessa_conversation::application::{error_code, refusal_causes, ConversationError};
use nessa_conversation::refused_command::applied;
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

pub use permission_rules::CatalogRules;
pub use project_rules::ServiceProjectRules;
pub use reply_styles::ServiceReplyStyles;
pub use running::ServiceRunning;
pub use upkeep::ServiceUpkeep;
pub use voice::ServiceDecisions;

use crate::failed::Failed;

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

fn not_read(command: ProductMethod) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(command.as_str(), &error),
        applied: Applied::No,
    }
}

fn not_changed(command: ProductMethod) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(command.as_str(), &error),
        applied: applied(command, &error),
    }
}
