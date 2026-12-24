mod changes;
mod decisions;
mod permission_rules;
mod project_rules;
mod projects;
mod reply_styles;
mod running;
mod upkeep;
mod voice;

use nessa_conversation::application::{error_code, refusal_causes, ConversationError};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::Applied;

pub use changes::ServiceChanges;
pub use permission_rules::CatalogRules;
pub use project_rules::ServiceProjectRules;
pub use projects::{ServiceProjects, SourcesOfIssues};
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

fn not_read(method: &'static str) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(method, &error),
        applied: Applied::No,
    }
}

fn not_changed(
    method: &'static str,
    command: ChatCommand,
) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(method, &error),
        applied: applied(command, &error),
    }
}
