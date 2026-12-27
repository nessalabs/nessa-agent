use nessa_agent_domain::mcp_apps::ListedTool;

pub const MAX_APP_ARGUMENTS_BYTES: usize =
    nessa_agent_domain::agent_execution::tools::MAX_MCP_ARGUMENTS_BYTES;
pub const MAX_APP_RESULT_BYTES: usize = 56 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppFacts {
    pub server: String,
    pub has_ui: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppRefusal {
    AppUnknown,
    ServerMismatch,
    ToolNotForApp,
    RequestTooLarge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCallAdmission {
    Send,
    Approve,
}

pub fn known_app(app: Option<&AppFacts>) -> Result<&AppFacts, AppRefusal> {
    app.filter(|app| app.has_ui).ok_or(AppRefusal::AppUnknown)
}

pub fn listed_tool(tool: Option<&ListedTool>) -> Result<&ListedTool, AppRefusal> {
    tool.ok_or(AppRefusal::ToolNotForApp)
}

pub fn admit_listed_call(
    tool: &ListedTool,
    arguments_bytes: usize,
) -> Result<AppCallAdmission, AppRefusal> {
    if arguments_bytes > MAX_APP_ARGUMENTS_BYTES {
        return Err(AppRefusal::RequestTooLarge);
    }
    Ok(if tool.hints().destructive() {
        AppCallAdmission::Approve
    } else {
        AppCallAdmission::Send
    })
}

#[cfg(test)]
#[path = "../../tests/mcp_servers/app_call.rs"]
mod tests;
