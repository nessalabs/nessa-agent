//! A configured stdio MCP server, and why a set of them cannot be launched.
#![deny(missing_docs)]

use serde::Deserialize;
use std::{collections::HashSet, fmt, path::PathBuf};

/// Trusted stdio MCP server. This is host configuration, never model-supplied input.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdioMcpServer {
    /// Unique ASCII server name (letters, digits, hyphen, underscore; at most
    /// [`MAX_MCP_SERVER_NAME_BYTES`]).
    pub name: String,
    /// Absolute UTF-8 executable path, launched directly without shell interpolation.
    pub command: PathBuf,
    /// Ordered UTF-8 arguments. Never put credentials here: any process list shows them.
    #[serde(default)]
    pub args: Vec<String>,
}
impl StdioMcpServer {
    /// Why this server cannot be launched as configured, or `None` when it
    /// can: a name of ASCII letters, digits, `-` and `_`, 1 to
    /// [`MAX_MCP_SERVER_NAME_BYTES`] bytes, without
    /// `__` and neither starting nor ending with `_` (a harness names a tool
    /// `mcp__<server>__<tool>`, so the server's name must not run into the
    /// separators on either side); an absolute UTF-8
    /// executable; at most [`MAX_MCP_SERVER_ARGS`] arguments of at most
    /// [`MAX_MCP_SERVER_ARG_BYTES`] bytes, none holding NUL. The rules for
    /// one server; [`Self::problem_in`] adds the set's.
    pub fn problem(&self) -> Option<McpServerProblem> {
        if server_name_unacceptable(&self.name) {
            return Some(McpServerProblem::Name {
                server: self.name.clone(),
            });
        }
        if !self.command.is_absolute() || self.command.to_str().is_none() {
            return Some(McpServerProblem::Command {
                server: self.name.clone(),
            });
        }
        if self.args.len() > MAX_MCP_SERVER_ARGS
            || self
                .args
                .iter()
                .any(|arg| arg.len() > MAX_MCP_SERVER_ARG_BYTES || arg.contains('\0'))
        {
            return Some(McpServerProblem::Arguments {
                server: self.name.clone(),
            });
        }
        None
    }
    /// Why `servers` cannot be launched together, or `None` when they can:
    /// at most [`MAX_MCP_SERVERS`], each without a [`Self::problem`], each
    /// under a name of its own. The one statement of the set's rules: an ACP
    /// binding ([`AcpConfig`]) and the MCP client
    /// ([`McpServers`](nessa_mcp_client::McpServers), when it is
    /// built and when its set is replaced) both ask it. The first problem
    /// found is the one returned, the count before any server's.
    pub fn problem_in<'a>(
        servers: impl IntoIterator<Item = &'a StdioMcpServer>,
    ) -> Option<McpServerProblem> {
        let servers: Vec<_> = servers.into_iter().collect();
        if servers.len() > MAX_MCP_SERVERS {
            return Some(McpServerProblem::TooMany);
        }
        let mut names = HashSet::new();
        servers.into_iter().find_map(|server| {
            server.problem().or_else(|| {
                (!names.insert(&server.name)).then(|| McpServerProblem::DuplicateName {
                    server: server.name.clone(),
                })
            })
        })
    }
}

/// Whether `name` cannot be an MCP server name: empty, longer than
/// [`MAX_MCP_SERVER_NAME_BYTES`], holding `__`, starting or ending with `_`,
/// or holding anything but ASCII letters, digits, `-` and `_`. The one check
/// [`StdioMcpServer::problem`] and a remote server's name both ask.
pub fn server_name_unacceptable(name: &str) -> bool {
    name.is_empty()
        || name.len() > MAX_MCP_SERVER_NAME_BYTES
        || name.contains("__")
        || name.starts_with('_')
        || name.ends_with('_')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The most MCP servers one set may hold: what an ACP binding is given and
/// what the MCP client runs ([`StdioMcpServer::problem_in`]).
pub const MAX_MCP_SERVERS: usize = 16;
/// The most bytes in an MCP server's name ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_NAME_BYTES: usize = 64;
/// The most arguments an MCP server is started with
/// ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_ARGS: usize = 64;
/// The most bytes in one of an MCP server's arguments
/// ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_ARG_BYTES: usize = 8192;

/// Why a server, or a set of servers, cannot be launched as configured. The
/// one owner of those rules is [`StdioMcpServer::problem_in`] (with
/// [`StdioMcpServer::problem`] for one server's), and, for what a server
/// process is started with,
/// [`McpServerLaunch::problem`](nessa_mcp_client::McpServerLaunch::problem).
/// Branch on the variant; the text is for people. No variant carries an
/// environment variable's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerProblem {
    /// More than [`MAX_MCP_SERVERS`] servers.
    TooMany,
    /// Two servers are configured under this name.
    DuplicateName {
        /// The name configured twice.
        server: String,
    },
    /// The name is empty, longer than [`MAX_MCP_SERVER_NAME_BYTES`], holds `__`, starts or ends
    /// with `_`, or holds anything but ASCII letters, digits, `-` and `_`.
    Name {
        /// The name as it is configured.
        server: String,
    },
    /// The executable is not an absolute UTF-8 path.
    Command {
        /// The server's name.
        server: String,
    },
    /// More than [`MAX_MCP_SERVER_ARGS`] arguments, or one longer than
    /// [`MAX_MCP_SERVER_ARG_BYTES`] or holding NUL.
    Arguments {
        /// The server's name.
        server: String,
    },
    /// An environment variable's name is empty, longer than
    /// [`MAX_MCP_ENVIRONMENT_NAME_BYTES`](nessa_mcp_client::MAX_MCP_ENVIRONMENT_NAME_BYTES),
    /// starts with a digit, or holds anything but ASCII letters, digits and
    /// `_`.
    EnvironmentName {
        /// The server's name.
        server: String,
        /// The variable's name, any byte that is not UTF-8 replaced; never
        /// its value.
        name: String,
    },
    /// An environment variable's name is one a server may not be given:
    /// [`MCP_SESSION_VARIABLE`](nessa_mcp_client::MCP_SESSION_VARIABLE),
    /// which carries a host's session token to its stand-ins.
    ReservedEnvironmentName {
        /// The server's name.
        server: String,
        /// The reserved name.
        name: String,
    },
    /// An environment variable's value holds NUL, which no process can be
    /// given.
    EnvironmentValue {
        /// The server's name.
        server: String,
        /// The variable's name; never its value.
        name: String,
    },
    /// A remote server's URL is not HTTPS, or HTTP on an explicit loopback
    /// host, or it carries userinfo or a fragment.
    Url {
        /// The server's name.
        server: String,
    },
    /// Two remote servers are stored under this id.
    DuplicateServerId {
        /// One of the servers.
        server: String,
    },
}
impl fmt::Display for McpServerProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany => write!(f, "at most {MAX_MCP_SERVERS} MCP servers"),
            Self::DuplicateName { server } => {
                write!(f, "two MCP servers are configured as {server:?}")
            }
            Self::Name { server } => write!(f, "invalid MCP server name {server:?}"),
            Self::Command { server } => write!(
                f,
                "the MCP server {server:?}'s executable must be an absolute UTF-8 path"
            ),
            Self::Arguments { server } => {
                write!(f, "invalid arguments for the MCP server {server:?}")
            }
            Self::EnvironmentName { server, name } => write!(
                f,
                "invalid environment variable name {name:?} for the MCP server {server:?}"
            ),
            Self::ReservedEnvironmentName { server, name } => write!(
                f,
                "{name} is reserved and cannot be given to the MCP server {server:?}"
            ),
            Self::EnvironmentValue { server, name } => write!(
                f,
                "the environment variable {name} of the MCP server {server:?} holds NUL"
            ),
            Self::Url { server } => write!(
                f,
                "the MCP server {server:?}'s URL must be https, or http on loopback, with no userinfo or fragment"
            ),
            Self::DuplicateServerId { server } => {
                write!(f, "two remote MCP servers share an id ({server:?})")
            }
        }
    }
}
impl std::error::Error for McpServerProblem {}
