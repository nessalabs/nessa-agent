pub(super) mod agent_tools;
mod app_call_values;
pub(super) mod app_calls;
pub(in crate::application) mod browser_act;
mod browser_answers;
pub(super) mod browser_card;
pub(super) mod browser_reads;
pub(super) mod directory_tools;
pub(super) mod linked_folders;
pub(super) mod project_messages;
pub(super) mod screen_use;
pub(super) mod terminals;
mod tool_names;
pub(super) mod workspace_windows;

use super::wiring::{BrowserActsWiring, BrowserReadsWiring};
use crate::application::mcp_apps::McpAppPorts;
use crate::application::source_permits::SourcePermits;
use crate::application::AgentToolAudit;
use std::sync::Arc;
use tokio::sync::Semaphore;

pub(super) struct ToolsState {
    agent_tool_audit: Option<Arc<dyn AgentToolAudit>>,
    agent_tool_admissions: Arc<SourcePermits>,
    workspace_windows: Arc<crate::application::WorkspaceWindows>,
    workplaces: terminals::AgentWorkplaces,
    window_control_audit: Option<Arc<dyn crate::application::WindowControlAudit>>,
    screen_asks: Arc<crate::application::ScreenAsks>,
    screen_use_audit: Option<Arc<dyn crate::application::ScreenUseAudit>>,
    browser_reads: Option<BrowserReadsWiring>,
    browser_acts: Option<Arc<browser_act::BrowserActs>>,
    mcp_apps: Option<McpAppPorts>,
    app_calls: Arc<Semaphore>,
    directory_files: Option<Arc<dyn crate::application::DirectoryFiles>>,
    app_holdings: Option<Arc<dyn crate::application::AppHoldings>>,
    far_folders: Option<Arc<dyn crate::application::FarFolders>>,
    folder_asks: Arc<crate::application::FolderAsks>,
}

impl ToolsState {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        mcp_apps: Option<McpAppPorts>,
        agent_tool_audit: Option<Arc<dyn AgentToolAudit>>,
        window_control_audit: Option<Arc<dyn crate::application::WindowControlAudit>>,
        screen_use_audit: Option<Arc<dyn crate::application::ScreenUseAudit>>,
        browser_reads: Option<BrowserReadsWiring>,
        browser_acts: Option<BrowserActsWiring>,
        directory_files: Option<Arc<dyn crate::application::DirectoryFiles>>,
        app_holdings: Option<Arc<dyn crate::application::AppHoldings>>,
        far_folders: Option<Arc<dyn crate::application::FarFolders>>,
    ) -> Self {
        Self {
            agent_tool_audit,
            agent_tool_admissions: Arc::new(SourcePermits::new(
                crate::application::MAX_AGENT_TOOL_ADMISSIONS,
            )),
            workspace_windows: crate::application::WorkspaceWindows::new(),
            workplaces: Default::default(),
            window_control_audit,
            screen_asks: Arc::default(),
            screen_use_audit,
            browser_reads,
            browser_acts: browser_acts.map(browser_act::BrowserActs::from_wiring),
            mcp_apps,
            app_calls: Arc::new(Semaphore::new(app_calls::MAX_APP_CALLS)),
            directory_files,
            app_holdings,
            far_folders,
            folder_asks: Arc::default(),
        }
    }
}
