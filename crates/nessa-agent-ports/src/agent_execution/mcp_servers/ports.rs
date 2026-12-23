//! What a host asks of the MCP client, by the need each caller has. The client
//! implements all of them; a caller holds only the ones it uses and is tested
//! with a fake of those.
use super::{ListedPages, McpError, McpOwner, McpServerLaunch, RemoteMcpServer};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::{ListedTool, ToolUi, UiResource, UiResourceUri};
use serde_json::Value;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

/// The budget for opening a session: starting or reaching its server, and the
/// server's answer to `initialize`.
pub const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(30);

/// The budget of each request a session makes of its own: listing its tools and
/// reading a resource.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// A server's output, or a harness's input, as a session reads it.
pub type McpInput<'a> = Box<dyn AsyncRead + Unpin + Send + 'a>;
/// A server's input, or a harness's output, as a session writes it.
pub type McpOutput<'a> = Box<dyn AsyncWrite + Unpin + Send + 'a>;

/// The configured MCP servers as they are now.
pub trait McpConfigured: Send + Sync {
    /// The stdio servers, each as it is launched, in name order.
    fn configured(&self) -> Vec<McpServerLaunch>;
    /// The remote servers, in name order.
    fn configured_remotes(&self) -> Vec<RemoteMcpServer>;
}

/// The configured MCP servers, and their replacement: the live set owner's.
pub trait McpServerSet: McpConfigured {
    /// Replace both together. Openings from now on read the new set; a
    /// session already open keeps the server it was opened on.
    ///
    /// # Errors
    ///
    /// [`McpError::InvalidConfiguration`] when the set breaks a rule and
    /// [`McpError::Stopped`] once the client is stopping; the set is
    /// unchanged on both.
    fn replace_all(
        &self,
        servers: Vec<McpServerLaunch>,
        remotes: Vec<RemoteMcpServer>,
    ) -> Result<(), McpError>;
}

/// Opening a session under a conversation's grant. Each opening is a session of its own.
/// Dropping an opening future leaves nothing running.
#[async_trait::async_trait]
pub trait McpOpener: Send + Sync {
    /// Open the stdio server `admitted` names for `owner`'s grant, only while
    /// it is still configured exactly as `admitted`.
    ///
    /// # Errors
    ///
    /// [`McpError::NotConfigured`] and [`McpError::ConfigurationChanged`] for
    /// a set replaced since the admission, [`McpError::Closed`] for a grant
    /// revoked before or while it opens and for nothing else,
    /// [`McpError::Stopped`], and what starting the server failed with.
    async fn open_as(
        &self,
        admitted: &McpServerLaunch,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError>;
    /// Open the remote server `admitted` names for `owner`'s grant, only while
    /// its id and URL are still configured.
    ///
    /// # Errors
    ///
    /// As [`Self::open_as`], with [`McpError::Unreachable`],
    /// [`McpError::Unauthorized`] and [`McpError::InsufficientScope`].
    async fn open_remote_as(
        &self,
        admitted: &RemoteMcpServer,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError>;
}

/// Opening a session outside any conversation, on a server configured or not.
/// Dropping an opening future leaves nothing running.
#[async_trait::async_trait]
pub trait McpOnceOpener: Send + Sync {
    /// Open `launch` once, configured or not, outside any conversation.
    ///
    /// # Errors
    ///
    /// [`McpError::InvalidConfiguration`] before anything is launched,
    /// [`McpError::Stopped`], and what starting the server failed with.
    async fn open_once(
        &self,
        launch: &McpServerLaunch,
    ) -> Result<Box<dyn OpenMcpSession>, McpError>;
    /// Open `remote` once, configured or not, outside any conversation.
    ///
    /// # Errors
    ///
    /// As [`McpOpener::open_remote_as`], less the grant's and the set's.
    async fn open_remote_once(
        &self,
        remote: &RemoteMcpServer,
    ) -> Result<Box<dyn OpenMcpSession>, McpError>;
}

/// Opening a session on a server its caller started and stops.
#[async_trait::async_trait]
pub trait McpOverStreams: Send + Sync {
    /// Open a session on the server whose stdout is `output` and stdin is
    /// `input`. A frame past `frame_limit` bytes ends it with
    /// [`McpError::TooLarge`].
    ///
    /// # Errors
    ///
    /// [`McpError::Stopped`], [`McpError::Handshake`], [`McpError::Timeout`]
    /// and [`McpError::ServerGone`].
    async fn open_over(
        &self,
        server: &str,
        output: McpInput<'static>,
        input: McpOutput<'static>,
        frame_limit: usize,
    ) -> Result<Box<dyn OpenMcpSession>, McpError>;
}

/// What the tools a conversation's sessions listed declared of their UI.
pub trait McpDeclaredUis: Send + Sync {
    /// What the tool an observed call names declared in `_meta.ui`; `None`
    /// without an open session, a finished list, or one tool for the call.
    fn tool_ui(&self, session: &SessionId, call: &McpTool) -> Option<ToolUi>;
}

/// An MCP App's side of a conversation: what the conversation's own newest
/// open session of a server listed, and calls on that same session.
#[async_trait::async_trait]
pub trait McpSessionCalls: Send + Sync {
    /// The tool `name` as `server` listed it ([`ListedTool::named`]).
    ///
    /// # Errors
    ///
    /// [`McpError::NoSession`] when `session` has no open session of `server`.
    fn listed_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
    ) -> Result<Option<ListedTool>, McpError>;
    /// Call the tool `name` within `timeout`. A call not answered by then, or
    /// whose future is dropped, is cancelled at the server.
    ///
    /// # Errors
    ///
    /// [`McpError::NoSession`], [`McpError::Timeout`], [`McpError::Remote`],
    /// [`McpError::Malformed`], [`McpError::Busy`], and why the session ended.
    async fn call_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError>;
    /// Read the MCP App at `uri` within `timeout`.
    ///
    /// # Errors
    ///
    /// As [`Self::call_tool`], with [`McpError::NotAnApp`] and
    /// [`McpError::TooLarge`].
    async fn read_app_resource(
        &self,
        session: &SessionId,
        server: &str,
        uri: &UiResourceUri,
        timeout: Duration,
    ) -> Result<UiResource, McpError>;
}

/// One open session on a server. Dropping it ends the session and whatever was
/// started for it at once.
#[async_trait::async_trait]
pub trait OpenMcpSession: Send + Sync {
    /// The tools on the first `max_pages` pages, and whether there were more,
    /// each page within [`REQUEST_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// [`McpError::Timeout`], [`McpError::Malformed`], [`McpError::Remote`],
    /// and why the session ended.
    async fn list_tool_pages(&self, max_pages: usize) -> Result<ListedPages, McpError>;
    /// Read the MCP App at `uri` within [`REQUEST_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// As [`Self::list_tool_pages`], with [`McpError::NotAnApp`] and
    /// [`McpError::TooLarge`].
    async fn read_ui_resource(&self, uri: &UiResourceUri) -> Result<UiResource, McpError>;
    /// Call the tool `name` within `timeout`. A call not answered by then, or
    /// whose future is dropped, is cancelled at the server.
    ///
    /// # Errors
    ///
    /// As [`McpSessionCalls::call_tool`], less [`McpError::NoSession`].
    async fn call_tool(
        &self,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError>;
    /// Wait until the first background tool list settled or the session ended.
    async fn wait_initial_list(&self);
    /// Serve a harness until it closes or the server ends, then close.
    async fn serve(self: Box<Self>, input: McpInput<'_>, output: McpOutput<'_>);
    /// Close the session and return once its server is stopped.
    async fn close(&self);
}
