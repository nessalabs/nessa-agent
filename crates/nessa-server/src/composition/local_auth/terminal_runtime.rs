use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn prepare_terminal_runtime(
    namespace: &Path,
    helper: Option<PathBuf>,
    host: &Arc<crate::terminal::SystemTerminalHost>,
) -> Option<Arc<crate::terminal::TerminalHub>> {
    match crate::terminal::prepared_engine(namespace, helper) {
        Ok(engine) => {
            let hub = crate::terminal::TerminalHub::with_resume(
                Some(engine),
                Arc::new(crate::terminal::SystemTerminalClock),
                Some(crate::terminal::ResumeParts {
                    store: Arc::new(crate::terminal::FileResumeStore::new(
                        namespace.join("terminals"),
                    )),
                    processes: Arc::new(crate::terminal::SystemProcesses),
                }),
            );
            if hub.restore_when_ready(std::time::Duration::from_secs(2)) {
                let resumed = hub.resume_saved(host.as_ref());
                if resumed > 0 {
                    tracing::info!(resumed, "terminal programs resumed after restart");
                }
            } else {
                let later = Arc::clone(&hub);
                let later_host = Arc::clone(host);
                let _ = std::thread::Builder::new()
                    .name("terminal-restore".into())
                    .spawn(move || {
                        if later.restore_when_ready(std::time::Duration::from_secs(24 * 60 * 60)) {
                            let resumed = later.resume_saved(later_host.as_ref());
                            if resumed > 0 {
                                tracing::info!(resumed, "terminal programs resumed after restart");
                            }
                        }
                    });
            }
            Some(hub)
        }
        Err(unavailable) => {
            tracing::warn!(
                reason = unavailable.reason(),
                detail = %unavailable,
                "terminals unavailable at startup"
            );
            None
        }
    }
}
