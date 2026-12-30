use super::{domain_browser_tool, options, ReviewAsk, ALLOW, ALLOW_APP, DENY};
use crate::application::mcp_apps::McpAppRef;
use crate::domain::BrowserTool;
use nessa_projection::permission_option;
use nessa_session_view::view::{
    ConversationBrowserAsk, ConversationPermission, ConversationPermissionOptionEffect,
    ConversationPermissionOrigin,
};

fn browser_options(
    ask: ReviewAsk,
    browser: &ConversationBrowserAsk,
) -> Vec<(&'static str, String, ConversationPermissionOptionEffect)> {
    let tool = domain_browser_tool(browser.tool);
    let saved = tool.rule_tool();
    let does = if saved == BrowserTool::Read.name() {
        "reading"
    } else if saved == BrowserTool::Navigate.name() {
        "opening"
    } else {
        "on"
    };
    let always = browser
        .site
        .as_ref()
        .filter(|_| tool != BrowserTool::Tabs)
        .map(|site| format!("Always allow {does} {site}"))
        .filter(|_| options(ask).iter().any(|&(id, _, _)| id == ALLOW_APP));
    let mut offered = vec![(
        ALLOW,
        "Allow once".to_owned(),
        ConversationPermissionOptionEffect::Allow,
    )];
    if let Some(label) = always {
        offered.push((ALLOW_APP, label, ConversationPermissionOptionEffect::Allow));
    }
    offered.push((
        DENY,
        "Deny".to_owned(),
        ConversationPermissionOptionEffect::Deny,
    ));
    offered
}

pub(super) fn review_of(
    key: &str,
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    tool: &str,
    arguments_json: &str,
) -> ConversationPermission {
    ConversationPermission {
        review: key.to_owned(),
        execution_id: app.execution_id.clone(),
        permission_id: permission_id.to_owned(),
        tool_id: app.tool_id.clone(),
        title: match ask {
            ReviewAsk::RunTool => format!("An app asks to run {tool} on {server}"),
            ReviewAsk::SendMessage => {
                format!("The {tool} app on {server} asks to send a message as you")
            }
            ReviewAsk::WriteFolder => {
                "A remote agent asks to write in the folder you shared".to_owned()
            }
            ReviewAsk::BrowserEffect => "An agent asks to use the browser".to_owned(),
            ReviewAsk::BrowserRead => "An agent asks to read a browser tab".to_owned(),
            ReviewAsk::BrowserTabs => "An agent asks to see your browser tabs".to_owned(),
            ReviewAsk::PublishPage => "An agent asks to publish a page".to_owned(),
        },
        tool_name: tool.to_owned(),
        arguments_json: arguments_json.to_owned(),
        options: options(ask)
            .iter()
            .map(|&(id, label, effect)| permission_option(id, label, effect, false))
            .collect(),
        origin: ConversationPermissionOrigin::App {
            server: server.to_owned(),
            tool: tool.to_owned(),
        },
        ask: ask.shown(),
        deadline: None,
        browser: None,
        publish: None,
        push: None,
    }
}

pub(super) fn browser_review(
    review: ConversationPermission,
    ask: ReviewAsk,
    browser: ConversationBrowserAsk,
) -> ConversationPermission {
    ConversationPermission {
        options: browser_options(ask, &browser)
            .iter()
            .map(|(id, label, effect)| permission_option(id, label, *effect, false))
            .collect(),
        browser: Some(browser),
        ..review
    }
}

pub(super) fn encoded_len(review: &ConversationPermission) -> usize {
    serde_json::to_vec(review).map_or(usize::MAX, |encoded| encoded.len())
}
