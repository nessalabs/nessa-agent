use crate::agents::application::{CaptureRequest, HostEnvironment, LoginShell, ShellEnvironment};
use crate::agents::infrastructure::AccountLoginShell;
use nessa_protocol::agents::AgentId;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn start(bundle: Option<&Path>) -> Arc<dyn HostEnvironment> {
    let shell: Arc<dyn LoginShell> = Arc::new(nessa_eval_control::login_shell().map_or_else(
        AccountLoginShell::for_current_user,
        AccountLoginShell::named,
    ));
    Arc::new(ShellEnvironment::start(
        shell,
        CaptureRequest::for_agents(AgentId::ALL.iter().copied()),
        staged_directories(bundle),
    ))
}

fn staged_directories(bundle: Option<&Path>) -> Vec<PathBuf> {
    bundle
        .map(Path::to_path_buf)
        .into_iter()
        .chain(
            std::env::current_exe()
                .ok()
                .and_then(|executable| executable.parent().map(Path::to_path_buf)),
        )
        .collect()
}
