use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use nessa_agent_launch::protocol::{GIT_CREDENTIAL_SOCKET, TOKEN_SOCKET};

pub use nessa_protocol::sandbox_runner::WORKSPACE;
pub const NATIVE_STORE: &str = "/var/lib/nessa-runner/native";
pub const RUN_DIRECTORY: &str = "/run/nessa";
pub const TURNS: &str = "/run/nessa/turns";
pub const MCP_SOCKET: &str = "/run/nessa/mcp.sock";
pub const CONTROL_SOCKET: &str = "/run/nessa/runner-control.sock";
pub const TOKEN_HELPER: &str = "/opt/nessa/bin/nessa-token-helper";
pub const GIT_CREDENTIAL_HELPER: &str = "/opt/nessa/bin/nessa-git-credential";
pub const MCP_STAND_IN: &str = nessa_protocol::mcp_stand_in::IMAGE_PATH;
pub const ARCHIVE_WORKSPACE: &str = "workspace";
pub const ARCHIVE_NATIVE: &str = "native";
pub const REBASED_SOCKETS: &str = "/tmp";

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
        Self {
            root: root.into().components().collect(),
        }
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

    pub fn in_workspace(&self, cwd: &str) -> Option<PathBuf> {
        let relative = Path::new(cwd).strip_prefix(WORKSPACE).ok()?;
        let mut kept: Vec<&std::ffi::OsStr> = Vec::new();
        for component in relative.components() {
            match component {
                Component::Normal(name) => kept.push(name),
                Component::CurDir => {}
                Component::ParentDir => {
                    kept.pop()?;
                }
                Component::RootDir | Component::Prefix(_) => return None,
            }
        }
        Some(
            kept.into_iter()
                .fold(self.workspace(), |at, name| at.join(name)),
        )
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
        self.socket(TOKEN_SOCKET)
    }

    pub fn git_credential_socket(&self) -> PathBuf {
        self.socket(GIT_CREDENTIAL_SOCKET)
    }

    pub fn mcp_socket(&self) -> PathBuf {
        self.socket(MCP_SOCKET)
    }

    pub fn control_socket(&self) -> PathBuf {
        self.socket(CONTROL_SOCKET)
    }

    pub fn socket(&self, fixed: &str) -> PathBuf {
        if self.is_system() {
            return PathBuf::from(fixed);
        }
        let digest = Sha256::digest(self.root.as_os_str().as_encoded_bytes());
        let name = Path::new(fixed).file_name().unwrap_or_default();
        Path::new(REBASED_SOCKETS)
            .join(format!("nessa-runner-{}", hex::encode(&digest[..8])))
            .join(name)
    }

    pub fn archive_roots(&self) -> [(&'static str, PathBuf); 2] {
        [
            (ARCHIVE_WORKSPACE, self.workspace()),
            (ARCHIVE_NATIVE, self.native_store()),
        ]
    }
}

#[cfg(test)]
mod cwd_tests {
    use super::*;

    #[test]
    fn spec_ttoken_006_a_helper_and_the_runner_name_the_same_socket_under_any_root() {
        for paths in [
            RunnerPaths::system(),
            RunnerPaths::under("/a/long/rebased/root"),
        ] {
            assert_eq!(paths.socket(TOKEN_SOCKET), paths.token_socket());
            assert_eq!(
                paths.socket(GIT_CREDENTIAL_SOCKET),
                paths.git_credential_socket()
            );
            assert_eq!(paths.socket(MCP_SOCKET), paths.mcp_socket());
            assert_eq!(paths.socket(CONTROL_SOCKET), paths.control_socket());
        }
        let runner = RunnerPaths::under("/a/long/rebased/root");
        let helper = RunnerPaths::under(runner.at("/"));
        assert_eq!(helper.token_socket(), runner.token_socket());
        assert_eq!(
            helper.git_credential_socket(),
            runner.git_credential_socket()
        );
        assert_eq!(runner.mcp_socket(), helper.mcp_socket());
        assert_eq!(
            runner.mcp_socket(),
            RunnerPaths::under("/a/long/rebased/root/").mcp_socket()
        );
        let rebased = RunnerPaths::under("/a/long/rebased/root").mcp_socket();
        assert!(rebased.starts_with(REBASED_SOCKETS));
        assert!(rebased.as_os_str().len() < 100);
    }

    #[test]
    fn a_task_cwd_resolves_parents_and_stays_in_the_workspace() {
        let paths = RunnerPaths::under("/r");
        let at = |cwd| paths.in_workspace(cwd);
        assert_eq!(at("/workspace"), Some(PathBuf::from("/r/workspace")));
        assert_eq!(
            at("/workspace/src/../build"),
            Some(PathBuf::from("/r/workspace/build"))
        );
        assert_eq!(
            at("/workspace/./a/b/.."),
            Some(PathBuf::from("/r/workspace/a"))
        );
        assert_eq!(at("/workspace/.."), None);
        assert_eq!(at("/workspace/a/../../etc"), None);
        assert_eq!(at("/etc"), None);
        assert_eq!(at("/workspacex"), None);
    }
}
