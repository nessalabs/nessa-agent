use crate::application::mcp_apps::McpAppRef;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use std::fmt;

#[derive(Clone, Debug)]
pub struct McpAppCall {
    pub app: McpAppRef,
    pub server: String,
    pub tool: String,
    pub arguments_json: Option<String>,
}

#[derive(Clone, Debug)]
pub struct McpAppRead {
    pub app: McpAppRef,
    pub server: String,
    pub uri: String,
}

#[derive(Clone, Debug)]
pub struct McpAppMessage {
    pub app: McpAppRef,
    pub server: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct McpAppContextUpdate {
    pub app: McpAppRef,
    pub server: String,
    pub text: Option<String>,
    pub structured_content_json: Option<String>,
}

#[derive(Clone)]
pub struct McpAppResource {
    pub uri: String,
    pub size: usize,
    pub sha256: String,
    pub ticket: String,
    pub csp: UiCsp,
    pub permissions: UiPermissions,
    pub domain: Option<String>,
    pub prefers_border: Option<bool>,
}
impl fmt::Debug for McpAppResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpAppResource")
            .field("uri", &self.uri)
            .field("size", &self.size)
            .field("sha256", &self.sha256)
            .field("ticket", &"<redacted>")
            .field("csp", &self.csp)
            .field("permissions", &self.permissions)
            .field("domain", &self.domain)
            .field("prefers_border", &self.prefers_border)
            .finish()
    }
}
