//! What a stdio MCP server is started with, and why a set of servers, stdio and
//! remote, cannot be configured together.
#![deny(missing_docs)]

use super::{McpServerProblem, RemoteMcpServer, StdioMcpServer, MAX_MCP_SERVERS};
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

/// The environment variable a host's MCP stand-ins carry their session
/// token in. A server process is never given it
/// ([`McpServerProblem::ReservedEnvironmentName`]), so a server cannot read a
/// token meant for the gateway, nor pass one on.
pub use nessa_types::mcp::SESSION_VARIABLE as MCP_SESSION_VARIABLE;

/// The most bytes in the name of a variable a server is started with
/// ([`McpServerLaunch::problem`]).
pub const MAX_MCP_ENVIRONMENT_NAME_BYTES: usize = 256;

/// One configured stdio server and what it is started with.
///
/// Its `Debug` names the environment's variables and never prints their
/// values, which may be credentials
/// (`a_launch_prints_its_environment_names_never_its_values`). Two launches
/// are equal when every field is: what `McpServers::open_as` compares.
#[derive(Clone, PartialEq, Eq)]
pub struct McpServerLaunch {
    /// The trusted configuration: name, absolute executable, arguments.
    pub server: StdioMcpServer,
    /// The server's working directory.
    pub working_directory: PathBuf,
    /// The server's whole environment; nothing is inherited.
    pub environment: BTreeMap<OsString, OsString>,
}
impl std::fmt::Debug for McpServerLaunch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpServerLaunch")
            .field("server", &self.server)
            .field("working_directory", &self.working_directory)
            .field("environment", &self.environment.keys().collect::<Vec<_>>())
            .finish()
    }
}
impl McpServerLaunch {
    /// Why this server cannot be started as configured, or `None` when it
    /// can: its [`StdioMcpServer::problem`], then its environment — each
    /// name 1 to [`MAX_MCP_ENVIRONMENT_NAME_BYTES`] bytes of ASCII letters,
    /// digits and `_`, not starting with a
    /// digit, and not [`MCP_SESSION_VARIABLE`]; each value without NUL.
    pub fn problem(&self) -> Option<McpServerProblem> {
        self.server.problem().or_else(|| {
            self.environment.iter().find_map(|(name, value)| {
                let Some(name) = name.to_str().filter(|name| {
                    (1..=MAX_MCP_ENVIRONMENT_NAME_BYTES).contains(&name.len())
                        && !name.starts_with(|c: char| c.is_ascii_digit())
                        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                }) else {
                    return Some(McpServerProblem::EnvironmentName {
                        server: self.server.name.clone(),
                        name: name.to_string_lossy().into_owned(),
                    });
                };
                if name == MCP_SESSION_VARIABLE {
                    return Some(McpServerProblem::ReservedEnvironmentName {
                        server: self.server.name.clone(),
                        name: name.to_owned(),
                    });
                }
                value
                    .as_encoded_bytes()
                    .contains(&0)
                    .then(|| McpServerProblem::EnvironmentValue {
                        server: self.server.name.clone(),
                        name: name.to_owned(),
                    })
            })
        })
    }
    /// Why `launches` cannot run together, or `None` when they can: the
    /// set's rules ([`StdioMcpServer::problem_in`]), then each launch's
    /// [`Self::problem`]. What `McpServers::new` and `McpServers::replace`
    /// ask.
    pub fn problem_in(launches: &[McpServerLaunch]) -> Option<McpServerProblem> {
        StdioMcpServer::problem_in(launches.iter().map(|launch| &launch.server))
            .or_else(|| launches.iter().find_map(Self::problem))
    }
}

/// Why `servers` and `remotes` cannot be configured together, or `None`.
/// The count is [`MAX_MCP_SERVERS`] across both, names are unique across
/// both, remote ids are unique, and each entry's own rules apply. The first
/// problem found is the one returned, the count before any server's.
pub fn configuration_problem(
    servers: &[McpServerLaunch],
    remotes: &[RemoteMcpServer],
) -> Option<McpServerProblem> {
    if servers.len() + remotes.len() > MAX_MCP_SERVERS {
        return Some(McpServerProblem::TooMany);
    }
    let mut names = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    for launch in servers {
        if let Some(problem) = launch.problem() {
            return Some(problem);
        }
        if !names.insert(launch.server.name.clone()) {
            return Some(McpServerProblem::DuplicateName {
                server: launch.server.name.clone(),
            });
        }
    }
    for remote in remotes {
        if let Some(problem) = remote.problem() {
            return Some(problem);
        }
        if !names.insert(remote.name().to_owned()) {
            return Some(McpServerProblem::DuplicateName {
                server: remote.name().to_owned(),
            });
        }
        if !ids.insert(remote.id()) {
            return Some(McpServerProblem::DuplicateServerId {
                server: remote.name().to_owned(),
            });
        }
    }
    None
}
