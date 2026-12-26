pub(super) mod agent_tools;
pub(super) mod app_calls;
pub(in crate::application) mod browser_act;
pub(super) mod browser_card;
pub(super) mod browser_reads;
pub(super) mod directory_tools;
pub(super) mod linked_folders;
pub(super) mod project_messages;
pub(super) mod terminals;
pub(super) mod workspace_windows;

use crate::application::mcp_apps::McpAppPorts;
use crate::application::source_permits::SourcePermits;
use crate::application::AgentToolAudit;
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;

pub(super) struct ToolsState {
    /// Acknowledges a source turn's delegation decision before target work.
    agent_tool_audit: OnceLock<Arc<dyn AgentToolAudit>>,
    /// Physical source admission owners retain their slot after response loss.
    agent_tool_admissions: Arc<SourcePermits>,
    /// What each person's open desktop windows show, for their agents.
    workspace_windows: Arc<crate::application::WorkspaceWindows>,
    /// Where each open conversation's agent works, for a Run in it.
    workplaces: terminals::AgentWorkplaces,
    /// Where each window change is recorded; unbound, every change is refused.
    window_control_audit: OnceLock<Arc<dyn crate::application::WindowControlAudit>>,
    browser_reads: OnceLock<browser_reads::BrowserReadBinding>,
    browser_acts: OnceLock<Arc<browser_act::BrowserActs>>,
    /// What an MCP App's calls go through; `None` with no MCP servers.
    mcp_apps: Option<McpAppPorts>,
    /// MCP App calls running, across every caller: each holds one of these
    /// on its own task until that task ends, so a caller that goes and comes
    /// back cannot leave calls running past the bound.
    app_calls: Arc<Semaphore>,
    directory_files: OnceLock<Arc<dyn crate::application::DirectoryFiles>>,
    app_holdings: OnceLock<Arc<dyn crate::application::AppHoldings>>,
    far_folders: OnceLock<Arc<dyn crate::application::FarFolders>>,
    folder_asks: Arc<crate::application::FolderAsks>,
}

impl ToolsState {
    pub(super) fn new(mcp_apps: Option<McpAppPorts>) -> Self {
        Self {
            agent_tool_audit: OnceLock::new(),
            agent_tool_admissions: Arc::new(SourcePermits::new(
                crate::application::MAX_AGENT_TOOL_ADMISSIONS,
            )),
            workspace_windows: crate::application::WorkspaceWindows::new(),
            workplaces: Default::default(),
            window_control_audit: OnceLock::new(),
            browser_reads: OnceLock::new(),
            browser_acts: OnceLock::new(),
            mcp_apps,
            app_calls: Arc::new(Semaphore::new(app_calls::MAX_APP_CALLS)),
            directory_files: OnceLock::new(),
            app_holdings: OnceLock::new(),
            far_folders: OnceLock::new(),
            folder_asks: Arc::default(),
        }
    }
}
