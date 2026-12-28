#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(unix)]
mod mcp;
#[cfg(unix)]
mod shell;

#[cfg(any(unix, test))]
use nessa_types::mcp::{LENT_TOOLS_PASS_VARIABLE, LENT_TOOLS_SOCKET_VARIABLE};
#[cfg(unix)]
use shell::application::ShellService;
#[cfg(unix)]
use shell::infrastructure::{PrivateAudit, ShepherdRunner};
#[cfg(unix)]
use shepherd::SupervisorBuilder;
#[cfg(unix)]
use std::{path::PathBuf, sync::Arc};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "MCP shell stopped");
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(unix)]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 || args[0] != "--workspace" || args[2] != "--audit-directory" {
        return Err("expected --workspace PATH --audit-directory PATH".into());
    }
    let workspace = PathBuf::from(&args[1]);
    let directory = PathBuf::from(&args[3]);
    if !workspace.is_absolute() || !workspace.is_dir() || !directory.is_absolute() {
        return Err("workspace and audit directory must be absolute; workspace must exist".into());
    }
    let supervisor = SupervisorBuilder::new().build();
    let environment = command_environment(std::env::vars_os());
    let audit = Arc::new(PrivateAudit::new(directory)?);
    let service = Arc::new(ShellService::new(
        Arc::new(ShepherdRunner::new(supervisor.clone(), environment)),
        audit,
    ));
    let result = mcp::serve(service, workspace, uuid::Uuid::new_v4().to_string()).await;
    if let Err(error) = &result {
        tracing::error!(%error, "MCP serving ended with an unreported outcome");
    }
    let cleanup = supervisor.shutdown().await?;
    if !cleanup.scopes.iter().all(|scope| scope.all_verified()) {
        return Err("Shepherd could not verify process cleanup".into());
    }
    result
}

#[cfg(any(unix, test))]
fn command_environment(
    variables: impl Iterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    const KEPT: [&str; 9] = [
        "PATH",
        "HOME",
        "USER",
        "LOGNAME",
        "TMPDIR",
        "LANG",
        "LC_ALL",
        LENT_TOOLS_SOCKET_VARIABLE,
        LENT_TOOLS_PASS_VARIABLE,
    ];
    variables
        .filter(|(key, _)| key.to_str().is_some_and(|key| KEPT.contains(&key)))
        .collect()
}

#[cfg(not(unix))]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    Err("nessa-mcp shell currently requires Unix".into())
}

#[cfg(test)]
mod tests {
    use super::command_environment;

    #[test]
    fn spec_lent_005_commands_keep_the_chats_pass_and_drop_the_github_sign_in_and_other_credentials(
    ) {
        let given = [
            ("PATH", "/bin"),
            ("NESSA_TOOL_SOCKET", "/run/relay.sock"),
            ("NESSA_TOOL_PASS", "chat"),
            ("NESSA_MCP_SESSION", "x"),
            ("GH_TOKEN", "ghu_x"),
            ("GIT_CONFIG_COUNT", "2"),
            ("GIT_CONFIG_KEY_0", "credential.https://github.com.helper"),
            ("GIT_CONFIG_VALUE_1", "!f() { :; }; f"),
            ("GIT_CONFIG_GLOBAL", "/tmp/x"),
            ("GIT_CONFIG_KEY_", "x"),
            ("ANTHROPIC_API_KEY", "sk"),
            ("OPENAI_API_KEY", "sk"),
        ]
        .map(|(key, value)| (key.into(), value.into()));
        let kept: Vec<String> = command_environment(given.into_iter())
            .into_iter()
            .map(|(key, _)| key.into_string().unwrap())
            .collect();
        assert_eq!(kept, ["PATH", "NESSA_TOOL_SOCKET", "NESSA_TOOL_PASS"]);
    }
}
