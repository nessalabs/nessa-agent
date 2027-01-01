use super::{ReviewAsk, ALLOW, ALLOW_APP, APP_REVIEW_PREFIX, DENY, MAX_APP_REVIEW_BYTES};
use crate::application::mcp_apps::McpAppRef;
use crate::domain::BrowserTool;
use nessa_projection::permission_option;
use nessa_session_view::view::{
    ConversationBrowserAsk, ConversationBrowserTool, ConversationPermission,
    ConversationPermissionOptionEffect, ConversationPermissionOrigin,
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppReviewWait {
    pub execution_id: String,
    pub permission_id: String,
    pub tool_name: String,
    pub requested_at_ms: u64,
    pub ended_at_ms: Option<u64>,
    pub denied_by_person: bool,
}

pub(super) fn options(
    ask: ReviewAsk,
) -> &'static [(
    &'static str,
    &'static str,
    ConversationPermissionOptionEffect,
)] {
    const TOOL: [(&str, &str, ConversationPermissionOptionEffect); 2] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const MESSAGE: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow this app",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const BROWSER_READ: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow reading this site",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const BROWSER_EFFECT: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow this on this site",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    match ask {
        ReviewAsk::RunTool
        | ReviewAsk::WriteFolder
        | ReviewAsk::BrowserTabs
        | ReviewAsk::PublishPage => &TOOL,
        ReviewAsk::SendMessage => &MESSAGE,
        ReviewAsk::BrowserRead => &BROWSER_READ,
        ReviewAsk::BrowserEffect => &BROWSER_EFFECT,
    }
}

pub fn fits(
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    tool: &str,
    arguments_json: &str,
) -> bool {
    encoded_len(&review_of(
        &"0".repeat(32),
        permission_id,
        ask,
        app,
        server,
        tool,
        arguments_json,
    )) <= MAX_APP_REVIEW_BYTES
}

pub fn fits_browser(
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    arguments_json: &str,
    browser: &ConversationBrowserAsk,
) -> bool {
    encoded_len(&browser_review(
        review_of(
            &"0".repeat(32),
            permission_id,
            ask,
            app,
            server,
            browser_tool_name(browser.tool),
            arguments_json,
        ),
        ask,
        browser.clone(),
    )) <= MAX_APP_REVIEW_BYTES
}

pub const fn domain_browser_tool(tool: ConversationBrowserTool) -> BrowserTool {
    match tool {
        ConversationBrowserTool::BrowserTabs => BrowserTool::Tabs,
        ConversationBrowserTool::BrowserRead => BrowserTool::Read,
        ConversationBrowserTool::BrowserScreenshot => BrowserTool::Screenshot,
        ConversationBrowserTool::BrowserNavigate => BrowserTool::Navigate,
        ConversationBrowserTool::BrowserAct => BrowserTool::Act,
    }
}

pub const fn conversation_browser_tool(tool: BrowserTool) -> ConversationBrowserTool {
    match tool {
        BrowserTool::Tabs => ConversationBrowserTool::BrowserTabs,
        BrowserTool::Read => ConversationBrowserTool::BrowserRead,
        BrowserTool::Screenshot => ConversationBrowserTool::BrowserScreenshot,
        BrowserTool::Navigate => ConversationBrowserTool::BrowserNavigate,
        BrowserTool::Act => ConversationBrowserTool::BrowserAct,
    }
}

pub const fn browser_tool_name(tool: ConversationBrowserTool) -> &'static str {
    domain_browser_tool(tool).name()
}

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

pub fn new_review_id() -> String {
    format!("{APP_REVIEW_PREFIX}{}", Uuid::new_v4())
}
