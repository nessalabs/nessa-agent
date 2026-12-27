use nessa_agent_ports::agent_execution::mcp_servers::{
    configuration_problem, McpError, McpServerLaunch, McpServerProblem, McpServerSet,
    RemoteMcpServer, StdioMcpServer,
};
use nessa_mcp_servers::application::{LiveServerSet, LiveSetKept, ServerProblem};
use nessa_mcp_servers::domain::{
    ConfiguredMcpServer, StdioServer, StoredMcpServer, MANAGED_SERVER_NAME,
};
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, sync::Arc};

pub fn sdk_server(server: &StdioServer) -> StdioMcpServer {
    StdioMcpServer {
        name: server.name().to_owned(),
        command: server.command().to_owned(),
        args: server.args().to_vec(),
    }
}

#[derive(Clone)]
pub struct LaunchSettings {
    managed: Option<ConfiguredMcpServer>,
    bundled: bool,
    working_directory: PathBuf,
    environment: BTreeMap<OsString, OsString>,
}

impl std::fmt::Debug for LaunchSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchSettings")
            .field(
                "managed",
                &self.managed.as_ref().map(|managed| managed.server().name()),
            )
            .field("bundled", &self.bundled)
            .field("working_directory", &self.working_directory)
            .field("environment", &self.environment.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl LaunchSettings {
    pub fn new(
        configured: &[StoredMcpServer],
        bundled: bool,
        working_directory: PathBuf,
        environment: BTreeMap<OsString, OsString>,
    ) -> Self {
        Self {
            managed: configured
                .iter()
                .find_map(|server| server.managed().then(|| server.stdio().cloned()).flatten()),
            bundled,
            working_directory,
            environment,
        }
    }

    pub(super) fn launch(&self, server: &ConfiguredMcpServer) -> McpServerLaunch {
        let mut environment = self.environment.clone();
        for (name, value) in server.env() {
            environment.insert(name.into(), value.into());
        }
        McpServerLaunch {
            server: sdk_server(server.server()),
            working_directory: self.working_directory.clone(),
            environment,
        }
    }

    pub fn launch_set(
        &self,
        stored: &[StoredMcpServer],
    ) -> Result<(Vec<McpServerLaunch>, Vec<RemoteMcpServer>), McpServerProblem> {
        let mut stdio = Vec::new();
        let mut remotes = Vec::new();
        if let Some(managed) = &self.managed {
            stdio.push(managed.clone());
        }
        for server in stored {
            if server.name() == MANAGED_SERVER_NAME {
                continue;
            }
            match server {
                StoredMcpServer::Stdio(server) => stdio.push(server.clone()),
                StoredMcpServer::Remote(remote) => remotes.push(remote.clone()),
            }
        }
        let launches: Vec<McpServerLaunch> =
            stdio.iter().map(|server| self.launch(server)).collect();
        let remote_servers: Vec<RemoteMcpServer> = remotes
            .iter()
            .map(|remote| RemoteMcpServer::new(remote.id(), remote.name(), remote.url()))
            .collect::<Result<_, _>>()
            .map_err(|error| match error {
                McpError::InvalidConfiguration(problem) => problem,
                _ => McpServerProblem::Url {
                    server: "remote".into(),
                },
            })?;
        if let Some(problem) = configuration_problem(&launches, &remote_servers) {
            return Err(problem);
        }
        let launches = stdio
            .iter()
            .zip(launches)
            .filter(|(server, _)| server.enabled())
            .map(|(_, launch)| launch)
            .collect();
        let remotes = remotes
            .into_iter()
            .zip(remote_servers)
            .filter(|(stored, _)| stored.enabled())
            .map(|(_, remote)| remote)
            .collect();
        Ok((launches, remotes))
    }
}

pub struct LiveMcpServers {
    servers: Arc<dyn McpServerSet>,
    launches: LaunchSettings,
}

impl LiveMcpServers {
    pub fn new(servers: Arc<dyn McpServerSet>, launches: LaunchSettings) -> Self {
        Self { servers, launches }
    }
}

impl LiveServerSet for LiveMcpServers {
    fn managed(&self) -> Option<ConfiguredMcpServer> {
        self.launches.managed.clone()
    }

    fn bundled(&self) -> bool {
        self.launches.bundled
    }

    fn problem(&self, stored: &[StoredMcpServer]) -> Option<ServerProblem> {
        self.launches.launch_set(stored).err().map(problem)
    }

    fn replace(&self, stored: &[StoredMcpServer]) -> Result<(), LiveSetKept> {
        let (launches, remotes) = self.launches.launch_set(stored).map_err(|_| LiveSetKept)?;
        self.servers
            .replace_all(launches, remotes)
            .map_err(|_| LiveSetKept)
    }

    fn withdraw(&self, name: &str) -> Result<bool, LiveSetKept> {
        let launches = self.servers.configured();
        let remotes = self.servers.configured_remotes();
        let next_launches: Vec<_> = launches
            .iter()
            .filter(|launch| launch.server.name != name)
            .cloned()
            .collect();
        let next_remotes: Vec<_> = remotes
            .iter()
            .filter(|remote| remote.name() != name)
            .cloned()
            .collect();
        if next_launches.len() == launches.len() && next_remotes.len() == remotes.len() {
            return Ok(false);
        }
        self.servers
            .replace_all(next_launches, next_remotes)
            .map_err(|_| LiveSetKept)?;
        Ok(true)
    }
}

pub(super) fn problem(problem: McpServerProblem) -> ServerProblem {
    match problem {
        McpServerProblem::TooMany => ServerProblem::TooMany,
        McpServerProblem::DuplicateName { server } => ServerProblem::DuplicateName { server },
        McpServerProblem::Name { server } => ServerProblem::Name { server },
        McpServerProblem::Command { server } => ServerProblem::Command { server },
        McpServerProblem::Arguments { server } => ServerProblem::Arguments { server },
        McpServerProblem::EnvironmentName { server, name } => {
            ServerProblem::EnvironmentName { server, name }
        }
        McpServerProblem::ReservedEnvironmentName { server, name } => {
            ServerProblem::ReservedEnvironmentName { server, name }
        }
        McpServerProblem::EnvironmentValue { server, name } => {
            ServerProblem::EnvironmentValue { server, name }
        }
        McpServerProblem::Url { server } => ServerProblem::Url { server },
        McpServerProblem::DuplicateServerId { server } => {
            ServerProblem::DuplicateServerId { server }
        }
    }
}
