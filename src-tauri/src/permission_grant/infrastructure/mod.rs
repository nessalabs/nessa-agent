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
fn entries_it_clears(role: Role, is_bundled: bool, identifier: &str) -> Vec<String> {
    match role {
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
    let scheduler = Arc::new(scheduler::ThreadScheduler);
    #[cfg(target_os = "macos")]
    {
        let session = GrantSession::new(
            Arc::new(macos::SystemProbe::new(role)),
            Arc::new(macos::Settings::new(app.clone())),
            Arc::new(macos::Mouse),
            Arc::new(macos::Records::new(entries_it_clears(
                role,
                bundle.is_some(),
                &app.config().identifier,
            ))),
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
mod tests {
    use super::*;

    #[test]
    fn spec_permgrant_013_accessibility_is_not_asked_for_where_no_entry_helps() {
        assert_eq!(accessibility(true, || false), GrantStatus::Granted);
        assert_eq!(accessibility(false, || true), GrantStatus::NotGranted);
        assert_eq!(accessibility(false, || false), GrantStatus::NotApplicable);
    }

    #[test]
    fn spec_permgrant_013_only_the_panel_clears_the_entry_both_apps_share() {
        assert_eq!(
            entries_it_clears(Role::Panel, true, "so.nessa.app.panel"),
            ["so.nessa.app", "so.nessa.app.panel"]
        );
        assert!(entries_it_clears(Role::Nessa, true, "so.nessa.app").is_empty());
        assert!(entries_it_clears(Role::Panel, false, "so.nessa.app.panel").is_empty());
    }
}
