use nessa_mcp_servers::domain::AppRefusal;

use super::{ToolDecision, ToolPolicyUnavailable};

const OTHER_SERVER_TOOL: &str = "app.other_server_tool";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppQuestion<'a> {
    Reach {
        server: &'a str,
    },
    CallTool {
        server: &'a str,
        tool: &'a str,
        visible_to_app: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnreviewedMessage<'a> {
    pub server: &'a str,
    pub approval_mode: &'a str,
    pub trusted_app: bool,
}

pub trait AppCallPolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        app_server: &str,
        question: AppQuestion<'_>,
    ) -> Result<ToolDecision, ToolPolicyUnavailable>;

    fn message_unreviewed(
        &self,
        app_server: &str,
        message: UnreviewedMessage<'_>,
    ) -> Result<ToolDecision, ToolPolicyUnavailable>;
}

pub fn message_skips_review(
    evaluator: &dyn AppCallPolicyEvaluator,
    app_server: &str,
    message: UnreviewedMessage<'_>,
) -> bool {
    match evaluator.message_unreviewed(app_server, message) {
        Ok(ToolDecision::Allow { rules }) => {
            tracing::info!(app_server, ?rules, "MCP App message sent without a review");
            true
        }
        Ok(ToolDecision::Refuse { .. }) => false,
        Err(ToolPolicyUnavailable) => {
            tracing::error!(app_server, "MCP App message policy unavailable; asking");
            false
        }
    }
}

pub fn admit_app_question(
    evaluator: &dyn AppCallPolicyEvaluator,
    app_server: &str,
    question: AppQuestion<'_>,
) -> Result<Vec<String>, AppRefusal> {
    match evaluator.evaluate(app_server, question) {
        Ok(ToolDecision::Allow { rules }) => Ok(rules),
        Ok(ToolDecision::Refuse { rules }) => {
            tracing::info!(
                app_server,
                ?question,
                ?rules,
                "MCP App call refused by policy"
            );
            Err(match question {
                AppQuestion::Reach { .. } => AppRefusal::ServerMismatch,
                AppQuestion::CallTool { .. } if rules.iter().any(|id| id == OTHER_SERVER_TOOL) => {
                    AppRefusal::ServerMismatch
                }
                AppQuestion::CallTool { .. } => AppRefusal::ToolNotForApp,
            })
        }
        Err(ToolPolicyUnavailable) => {
            tracing::error!(
                app_server,
                ?question,
                "MCP App call policy unavailable; refused"
            );
            Err(match question {
                AppQuestion::Reach { .. } => AppRefusal::ServerMismatch,
                AppQuestion::CallTool { .. } => AppRefusal::ToolNotForApp,
            })
        }
    }
}
