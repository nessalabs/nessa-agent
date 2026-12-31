mod catalog;
pub(crate) mod commands;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::may_use_accessibility;
mod scheduler;
mod surface;
#[cfg(not(target_os = "macos"))]
mod unsupported;
mod wire;

use std::path::Path;
use std::sync::Arc;

use tauri::AppHandle;

use crate::permission_grant::application::{enclosing_app, GrantSession, GuideDrag};

#[derive(Clone)]
pub(crate) struct PermissionGrants {
    pub(crate) session: Arc<GrantSession>,
    pub(crate) drag: Arc<dyn GuideDrag>,
}

pub(crate) fn assemble(app: &AppHandle, executable: Option<&Path>) -> PermissionGrants {
    let bundle = executable.and_then(enclosing_app);
    let surface = Arc::new(surface::WindowSurface::new(app.clone()));
    let scheduler = Arc::new(scheduler::ThreadScheduler);
    #[cfg(target_os = "macos")]
    {
        let session = GrantSession::new(
            Arc::new(macos::SystemProbe),
            Arc::new(macos::Settings::new(app.clone())),
            Arc::new(macos::Records::new(
                bundle.as_ref().map(|_| app.config().identifier.clone()),
            )),
            surface,
            scheduler,
        );
        PermissionGrants {
            session,
            drag: Arc::new(macos::NativeDrag::new(app.clone(), bundle)),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = bundle;
        let session = GrantSession::new(
            Arc::new(unsupported::NoProbe),
            Arc::new(unsupported::NoSettings),
            Arc::new(unsupported::NoRecords),
            surface,
            scheduler,
        );
        PermissionGrants {
            session,
            drag: Arc::new(unsupported::NoDrag),
        }
    }
}
