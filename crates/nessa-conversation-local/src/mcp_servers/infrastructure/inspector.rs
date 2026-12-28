use super::live_set::{problem, LaunchSettings};
use nessa_agent_domain::mcp_apps::UiResourceUri;
use nessa_agent_ports::agent_execution::mcp_servers::{
    McpError, McpOnceOpener, McpServerLaunch, OpenMcpSession, RemoteMcpServer,
};
use nessa_agent_ports::clock::Clock;
use nessa_mcp_servers::application::{
    InspectBounds, InspectCut, InspectFailure, InspectFuture, InspectStop, InspectedTool,
    InspectedUi, Inspection, LaunchBegun, ServerInspector,
};
use nessa_mcp_servers::domain::StoredMcpServer;
use std::{collections::BTreeMap, sync::Arc};

pub struct McpServerInspector {
    servers: Arc<dyn McpOnceOpener>,
    launches: LaunchSettings,
    clock: Arc<dyn Clock>,
}

impl McpServerInspector {
    pub fn new(
        servers: Arc<dyn McpOnceOpener>,
        launches: LaunchSettings,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            servers,
            launches,
            clock,
        }
    }
}

impl ServerInspector for McpServerInspector {
    fn inspect(
        &self,
        server: &StoredMcpServer,
        bounds: InspectBounds,
        mut stop: InspectStop,
        begun: LaunchBegun,
    ) -> InspectFuture<'_> {
        let opening_target = match server {
            StoredMcpServer::Stdio(stdio) => OpenTarget::Stdio(self.launches.launch(stdio)),
            StoredMcpServer::Remote(remote) => {
                match RemoteMcpServer::new(remote.id(), remote.name(), remote.url()) {
                    Ok(remote) => OpenTarget::Remote(remote),
                    Err(McpError::InvalidConfiguration(refused)) => {
                        let problem = problem(refused);
                        return Box::pin(async move { Err(InspectFailure::Invalid(problem)) });
                    }
                    Err(_) => return Box::pin(async { Err(InspectFailure::StartFailed) }),
                }
            }
        };
        Box::pin(async move {
            if stop.given() {
                return Err(InspectFailure::Stopping);
            }
            begun.mark();
            let deadline = self.clock.now() + bounds.deadline;
            let session = tokio::select! {
                biased;
                opened = open_target(self.servers.as_ref(), &opening_target) => opened.map_err(opening)?,
                () = self.clock.sleep_until(deadline) => return Err(InspectFailure::TimedOut),
                () = stop.wait() => return Ok(stopped()),
            };
            let read = tokio::select! {
                read = read(session.as_ref(), bounds) => read,
                () = self.clock.sleep_until(deadline) => Err(InspectFailure::TimedOut),
                () = stop.wait() => Ok(stopped()),
            };
            let killed = match &read {
                Err(InspectFailure::TimedOut) => true,
                Ok(inspection) => inspection.cut == Some(InspectCut::Stopping),
                Err(_) => false,
            };
            if !killed {
                tokio::select! {
                    () = session.close() => {}
                    () = self.clock.sleep_until(deadline) => {}
                    () = stop.wait() => {}
                }
            }
            drop(session);
            read
        })
    }
}

enum OpenTarget {
    Stdio(McpServerLaunch),
    Remote(RemoteMcpServer),
}

async fn open_target(
    servers: &dyn McpOnceOpener,
    target: &OpenTarget,
) -> Result<Box<dyn OpenMcpSession>, McpError> {
    match target {
        OpenTarget::Stdio(launch) => servers.open_once(launch).await,
        OpenTarget::Remote(remote) => servers.open_remote_once(remote).await,
    }
}

fn stopped() -> Inspection {
    Inspection {
        tools: Vec::new(),
        cut: Some(InspectCut::Stopping),
    }
}

async fn read(
    session: &dyn OpenMcpSession,
    bounds: InspectBounds,
) -> Result<Inspection, InspectFailure> {
    let listed = session
        .list_tool_pages(bounds.max_tool_pages)
        .await
        .map_err(failure)?;
    let mut cut = listed.more.then_some(InspectCut::Tools);
    let mut read: BTreeMap<String, InspectedUi> = BTreeMap::new();
    let mut tools = Vec::with_capacity(listed.tools.len());
    for tool in &listed.tools {
        let ui = match tool.ui().resource_uri() {
            None => None,
            Some(uri) => ui(session, uri, &mut read, bounds, &mut cut).await?,
        };
        tools.push(InspectedTool {
            name: tool.tool().tool().to_owned(),
            read_only_hint: tool.hints().read_only_hint(),
            destructive_hint: tool.hints().destructive_hint(),
            ui,
        });
    }
    Ok(Inspection { tools, cut })
}

async fn ui(
    session: &dyn OpenMcpSession,
    uri: &UiResourceUri,
    read: &mut BTreeMap<String, InspectedUi>,
    bounds: InspectBounds,
    cut: &mut Option<InspectCut>,
) -> Result<Option<InspectedUi>, InspectFailure> {
    if let Some(known) = read.get(uri.as_str()) {
        return Ok(Some(known.clone()));
    }
    if read.len() >= bounds.max_ui_reads {
        cut.get_or_insert(InspectCut::Ui);
        return Ok(None);
    }
    let resource = session.read_ui_resource(uri).await.map_err(failure)?;
    let inspected = InspectedUi {
        uri: uri.as_str().to_owned(),
        csp: resource.csp().clone(),
        permissions: resource.permissions(),
    };
    read.insert(uri.as_str().to_owned(), inspected.clone());
    Ok(Some(inspected))
}

fn opening(error: McpError) -> InspectFailure {
    match error {
        McpError::Stopped => InspectFailure::Stopping,
        other => failure(other),
    }
}

fn failure(error: McpError) -> InspectFailure {
    match error {
        McpError::InvalidConfiguration(refused) => InspectFailure::Invalid(problem(refused)),
        McpError::Start(_) => InspectFailure::StartFailed,
        McpError::Timeout => InspectFailure::TimedOut,
        McpError::Remote { code, message } => InspectFailure::RemoteError { code, message },
        McpError::Handshake(_)
        | McpError::Malformed(_)
        | McpError::TooLarge(_)
        | McpError::NotAnApp => InspectFailure::Malformed,
        McpError::ServerGone
        | McpError::Closed
        | McpError::Stopped
        | McpError::Busy
        | McpError::NotConfigured
        | McpError::ConfigurationChanged
        | McpError::NoSession
        | McpError::SessionExpired
        | McpError::Unconfirmed => InspectFailure::Gone,
        McpError::Unreachable => InspectFailure::Unreachable,
        McpError::Unauthorized => InspectFailure::Unauthorized,
        McpError::InsufficientScope => InspectFailure::InsufficientScope,
        McpError::SessionCollision => InspectFailure::SessionCollision,
    }
}

#[cfg(all(test, unix))]
#[path = "../../../tests/mcp_servers/inspect.rs"]
mod tests;
