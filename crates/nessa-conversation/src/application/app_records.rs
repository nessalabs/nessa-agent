use nessa_auth::application::app_credential::AppCapability;
use nessa_auth::domain::PrincipalId;

use super::ConversationFuture;

pub const LIST_RECORDS_TOOL: &str = "records.list";
pub const READ_RECORD_TOOL: &str = "records.read";
pub const WRITE_RECORD_TOOL: &str = "records.write";

pub(crate) fn is_record_tool(tool: &str) -> bool {
    [LIST_RECORDS_TOOL, READ_RECORD_TOOL, WRITE_RECORD_TOOL].contains(&tool)
}

pub trait AppHoldings: Send + Sync {
    fn holds<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Vec<AppCapability>>;
}
