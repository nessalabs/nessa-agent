use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

static UNPREPARED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn unprepared_reason() -> Option<&'static str> {
    UNPREPARED.get().map(String::as_str)
}

pub fn prepared_engine(
    namespace: &Path,
    helper: Option<PathBuf>,
) -> Option<Arc<dyn TerminalEngine>> {
    #[cfg(all(unix, feature = "terminals"))]
    {
        let Some(helper) = helper.filter(|path| path.is_file()) else {
            let _ = UNPREPARED.set("terminal helper is missing".into());
            return None;
        };
        let directory = namespace.join("terminals");
        let socket = directory.join("helper.sock");
        if socket.as_os_str().len() > MAX_SOCKET_PATH {
            let _ = UNPREPARED.set("terminal helper socket path is too long".into());
            return None;
        }
        if std::fs::create_dir_all(&directory).is_err() {
            let _ = UNPREPARED.set("terminal helper directory could not be created".into());
            return None;
        }
        Some(SupervisedEngine::spawn_kept(socket, helper))
    }
    #[cfg(not(all(unix, feature = "terminals")))]
    {
        let _ = (namespace, helper);
        None
    }
}
