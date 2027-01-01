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

#[cfg(any(target_os = "macos", test))]
use nessa_permission_grant_core::Holder;
use tauri::AppHandle;

use crate::app_link::{nessa_bundle, Role};
#[cfg(any(target_os = "macos", test))]
use crate::app_link::{shared_identifier, PANEL_IDENTIFIER_SUFFIX};
#[cfg(target_os = "macos")]
use crate::permission_grant::application::bundle_of;
#[cfg(any(target_os = "macos", test))]
use crate::permission_grant::application::GrantStatus;
use crate::permission_grant::application::{name_of, GrantSession, GuideDrag};

#[derive(Clone)]
pub(crate) struct PermissionGrants {
    pub(crate) session: Arc<GrantSession>,
    pub(crate) drag: Arc<dyn GuideDrag>,
}

#[cfg(any(target_os = "macos", test))]
fn entries_it_clears(
    holder: Holder,
    role: Role,
    is_bundled: bool,
    identifier: &str,
) -> Vec<String> {
    match role {
        _ if holder == Holder::MessagesHelper => is_bundled
            .then(|| format!("{}.messages", shared_identifier(identifier)))
            .into_iter()
            .collect(),
        Role::Panel if is_bundled => {
            let nessa = shared_identifier(identifier);
            vec![
                nessa.to_owned(),
                format!("{nessa}{PANEL_IDENTIFIER_SUFFIX}"),
            ]
        }
        Role::Panel | Role::Nessa => Vec::new(),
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
    let scheduler = Arc::new(scheduler::AppScheduler::new(app.clone()));
    #[cfg(target_os = "macos")]
    {
        let messages = bundle
            .as_deref()
            .and_then(|nessa| bundle_of(Holder::MessagesHelper, nessa))
            .map(macos::MessagesHelper::new);
        let identifier = &app.config().identifier;
        let clears = |holder| entries_it_clears(holder, role, bundle.is_some(), identifier);
        let session = GrantSession::new(
            Arc::new(macos::SystemProbe::new(role, messages)),
            Arc::new(macos::Settings::new(app.clone())),
            Arc::new(macos::Mouse),
            Arc::new(macos::Records::new(
                clears(Holder::Nessa),
                clears(Holder::MessagesHelper),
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
