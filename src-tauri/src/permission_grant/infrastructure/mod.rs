mod catalog;
pub(crate) mod commands;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::{may_use_accessibility, run_if_asked_for_messages};
mod scheduler;
mod surface;
pub(crate) use surface::{GUIDE_LABEL, TARGET_LABEL};
#[cfg(not(target_os = "macos"))]
mod unsupported;
mod wire;

use std::path::Path;
use std::sync::Arc;

#[cfg(any(target_os = "macos", test))]
use nessa_permission_grant_core::Probe;
use tauri::AppHandle;

use crate::app_link::{nessa_bundle, Role};
#[cfg(any(target_os = "macos", test))]
use crate::app_link::{shared_identifier, PANEL_IDENTIFIER_SUFFIX};
#[cfg(any(target_os = "macos", test))]
use crate::permission_grant::application::GrantStatus;
use crate::permission_grant::application::{name_of, GrantSession, GuideDrag};

#[derive(Clone)]
pub(crate) struct PermissionGrants {
    pub(crate) session: Arc<GrantSession>,
    pub(crate) drag: Arc<dyn GuideDrag>,
}

#[cfg(any(target_os = "macos", test))]
const FORMER_MESSAGES_SUFFIX: &str = ".messages";

#[cfg(any(target_os = "macos", test))]
fn entries_it_clears(probe: Probe, role: Role, is_bundled: bool, identifier: &str) -> Vec<String> {
    let nessa = shared_identifier(identifier);
    let former = match (probe, role) {
        (Probe::FullDiskAccess, _) => FORMER_MESSAGES_SUFFIX,
        (_, Role::Panel) => PANEL_IDENTIFIER_SUFFIX,
        (_, Role::Nessa) => return Vec::new(),
    };
    if is_bundled {
        vec![nessa.to_owned(), format!("{nessa}{former}")]
    } else {
        Vec::new()
    }
}

#[cfg(any(target_os = "macos", test))]
fn accessibility(is_granted: bool, counts_as_nessa: impl FnOnce() -> bool) -> GrantStatus {
    if is_granted {
        GrantStatus::Granted
    } else if counts_as_nessa() {
        GrantStatus::NotGranted
    } else {
        GrantStatus::NotApplicable
    }
}

pub(crate) fn assemble(app: &AppHandle, executable: Option<&Path>, role: Role) -> PermissionGrants {
    let bundle = executable.and_then(|own| nessa_bundle(own, role));
    let surface = Arc::new(surface::WindowSurface::new(
        app.clone(),
        name_of(bundle.as_deref()),
    ));
    let scheduler = Arc::new(scheduler::ThreadScheduler);
    #[cfg(target_os = "macos")]
    {
        let full_disk = bundle.as_deref().map(macos::FullDisk::new);
        let identifier = app.config().identifier.clone();
        let is_bundled = bundle.is_some();
        let clears = move |probe| entries_it_clears(probe, role, is_bundled, &identifier);
        let session = GrantSession::new(
            Arc::new(macos::SystemProbe::new(role, full_disk)),
            Arc::new(macos::Settings::new(app.clone())),
            Arc::new(macos::Mouse),
            Arc::new(macos::Records::new(clears)),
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
            Arc::new(unsupported::NoPointer),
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

#[cfg(test)]
#[path = "../../../tests/permission_grant/assembly.rs"]
mod tests;
