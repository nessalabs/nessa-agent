use nessa_auth_ports::domain::PrincipalId;
use nessa_types::app_rights::PluginRight;

use super::ConversationFuture;
use crate::domain::ChannelId;

pub const LIST_RECORDS_TOOL: &str = "records.list";
pub const READ_RECORD_TOOL: &str = "records.read";
pub const WRITE_RECORD_TOOL: &str = "records.write";

pub const READ_MACHINES_TOOL: &str = "machines.read";
pub const USE_MACHINES_TOOL: &str = "machines.use";

pub const READ_WORKFLOWS_TOOL: &str = "workflows.read";
pub const CHANGE_WORKFLOWS_TOOL: &str = "workflows.change";

pub(crate) fn is_app_tool(tool: &str) -> bool {
    [
        LIST_RECORDS_TOOL,
        READ_RECORD_TOOL,
        WRITE_RECORD_TOOL,
        READ_MACHINES_TOOL,
        USE_MACHINES_TOOL,
        READ_WORKFLOWS_TOOL,
        CHANGE_WORKFLOWS_TOOL,
    ]
    .contains(&tool)
}

pub trait AppHoldings: Send + Sync {
    fn holds<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Vec<PluginRight>>;
    fn project_of<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Option<ChannelId>>;
}
