use std::sync::Arc;

use crate::composition::mcp_servers::McpComposition;
use crate::conversation::application::{McpAppAudit, McpAppPorts, TrustedApps};

pub(in crate::composition) fn mcp_app_ports(
    mcp: &mut McpComposition,
    audit: Arc<dyn McpAppAudit>,
    trusted: Arc<dyn TrustedApps>,
) -> McpAppPorts {
    let dropped = mcp.start_recorders(audit.clone());
    McpAppPorts {
        apps: Arc::new(
            nessa_conversation_local::mcp_servers::infrastructure::SessionApps(Arc::new(
                mcp.servers.clone(),
            )),
        ),
        audit,
        tickets: mcp.resource_tickets.clone(),
        dropped,
        policy: mcp.app_policy.clone(),
        trusted,
    }
}
