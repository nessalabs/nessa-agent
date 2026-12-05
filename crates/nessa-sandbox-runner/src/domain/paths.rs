use std::path::{Component, Path, PathBuf};

use nessa_agent_launch::protocol::{GIT_CREDENTIAL_SOCKET, TOKEN_SOCKET};

pub const WORKSPACE: &str = "/workspace";
pub const NATIVE_STORE: &str = "/var/lib/nessa-runner/native";
pub const RUN_DIRECTORY: &str = "/run/nessa";
pub const TURNS: &str = "/run/nessa/turns";
pub const MCP_SOCKET: &str = "/run/nessa/mcp.sock";
pub const CONTROL_SOCKET: &str = "/run/nessa/runner-control.sock";
pub const TOKEN_HELPER: &str = "/opt/nessa/bin/nessa-token-helper";
pub const GIT_CREDENTIAL_HELPER: &str = "/opt/nessa/bin/nessa-git-credential";
pub const MCP_STAND_IN: &str = "/opt/nessa/bin/nessa-mcp-stand-in";
pub const ARCHIVE_WORKSPACE: &str = "workspace";
pub const ARCHIVE_NATIVE: &str = "native";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunnerPaths {
    root: PathBuf,
}

impl RunnerPaths {
    pub fn system() -> Self {
        Self {
            root: PathBuf::from("/"),
        }
    }

    pub fn under(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn is_system(&self) -> bool {
        self.root == Path::new("/")
    }

    pub fn at(&self, fixed: &str) -> PathBuf {
        let relative: PathBuf = Path::new(fixed)
            .components()
            .filter(|component| matches!(component, Component::Normal(_)))
            .collect();
        self.root.join(relative)
    }

    pub fn workspace(&self) -> PathBuf {
        self.at(WORKSPACE)
    }

    pub fn native_store(&self) -> PathBuf {
        self.at(NATIVE_STORE)
    }

    pub fn native_store_of(&self, agent: &str) -> PathBuf {
        self.native_store().join(agent)
    }

    pub fn turn_home(&self, run: &str) -> PathBuf {
        self.at(TURNS).join(run).join("home")
    }

    pub fn turn_directory(&self, run: &str) -> PathBuf {
        self.at(TURNS).join(run)
    }

    pub fn run_directory(&self) -> PathBuf {
        self.at(RUN_DIRECTORY)
    }

    pub fn token_socket(&self) -> PathBuf {
        self.at(TOKEN_SOCKET)
    }

    pub fn git_credential_socket(&self) -> PathBuf {
        self.at(GIT_CREDENTIAL_SOCKET)
    }

    pub fn mcp_socket(&self) -> PathBuf {
        self.at(MCP_SOCKET)
    }

    pub fn control_socket(&self) -> PathBuf {
        self.at(CONTROL_SOCKET)
    }

    pub fn archive_roots(&self) -> [(&'static str, PathBuf); 2] {
        [
            (ARCHIVE_WORKSPACE, self.workspace()),
            (ARCHIVE_NATIVE, self.native_store()),
        ]
    }
}
