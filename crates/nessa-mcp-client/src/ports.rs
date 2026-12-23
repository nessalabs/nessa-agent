//! The ports a host calls this client through, implemented on [`McpServers`]
//! and [`McpSession`]. Each method is the client's own of the same name; only
//! the types of its session and streams differ.
use crate::{
    ListedPages, McpConfigured, McpDeclaredUis, McpError, McpInput, McpOnceOpener, McpOpener,
    McpOutput, McpOverStreams, McpOwner, McpServerLaunch, McpServerSet, McpServers, McpSession,
    McpSessionCalls, OpenMcpSession, RemoteMcpServer,
};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::{ListedTool, ToolUi, UiResource, UiResourceUri};
use serde_json::Value;
use std::time::Duration;

fn opened(session: Result<McpSession, McpError>) -> Result<Box<dyn OpenMcpSession>, McpError> {
    session.map(|session| Box::new(session) as Box<dyn OpenMcpSession>)
}

impl McpConfigured for McpServers {
    fn configured(&self) -> Vec<McpServerLaunch> {
        self.configured()
    }
    fn configured_remotes(&self) -> Vec<RemoteMcpServer> {
        self.configured_remotes()
    }
}

impl McpServerSet for McpServers {
    fn replace_all(
        &self,
        servers: Vec<McpServerLaunch>,
        remotes: Vec<RemoteMcpServer>,
    ) -> Result<(), McpError> {
        self.replace_all(servers, remotes)
    }
}

#[async_trait]
impl McpOpener for McpServers {
    async fn open_as(
        &self,
        admitted: &McpServerLaunch,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        opened(self.open_as(admitted, owner).await)
    }
    async fn open_remote_as(
        &self,
        admitted: &RemoteMcpServer,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        opened(self.open_remote_as(admitted, owner).await)
    }
}

#[async_trait]
impl McpOnceOpener for McpServers {
    async fn open_once(
        &self,
        launch: &McpServerLaunch,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        opened(self.open_once(launch).await)
    }
    async fn open_remote_once(
        &self,
        remote: &RemoteMcpServer,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        opened(self.open_remote_once(remote).await)
    }
}

#[async_trait]
impl McpOverStreams for McpServers {
    async fn open_over(
        &self,
        server: &str,
        output: McpInput<'static>,
        input: McpOutput<'static>,
        frame_limit: usize,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        opened(self.open_over(server, output, input, frame_limit).await)
    }
}

impl McpDeclaredUis for McpServers {
    fn tool_ui(&self, session: &SessionId, call: &McpTool) -> Option<ToolUi> {
        self.tool_ui(session, call)
    }
}

#[async_trait]
impl McpSessionCalls for McpServers {
    fn listed_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
    ) -> Result<Option<ListedTool>, McpError> {
        self.listed_tool(session, server, name)
    }
    async fn call_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        self.call_tool(session, server, name, arguments, timeout)
            .await
    }
    async fn read_app_resource(
        &self,
        session: &SessionId,
        server: &str,
        uri: &UiResourceUri,
        timeout: Duration,
    ) -> Result<UiResource, McpError> {
        self.read_app_resource(session, server, uri, timeout).await
    }
}

#[async_trait]
impl OpenMcpSession for McpSession {
    async fn list_tool_pages(&self, max_pages: usize) -> Result<ListedPages, McpError> {
        self.list_tool_pages(max_pages).await
    }
    async fn read_ui_resource(&self, uri: &UiResourceUri) -> Result<UiResource, McpError> {
        self.read_ui_resource(uri).await
    }
    async fn call_tool(
        &self,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        self.call_tool(name, arguments, timeout).await
    }
    async fn wait_initial_list(&self) {
        self.wait_initial_list().await;
    }
    async fn serve(self: Box<Self>, input: McpInput<'_>, output: McpOutput<'_>) {
        McpSession::serve(*self, input, output).await;
    }
    async fn close(&self) {
        self.close().await;
    }
}
