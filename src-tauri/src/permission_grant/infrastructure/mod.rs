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
    let scheduler = Arc::new(scheduler::ThreadScheduler);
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
        let clears = |role, is_bundled, identifier| {
            entries_it_clears(Holder::Nessa, role, is_bundled, identifier)
        };
        assert_eq!(
            clears(Role::Panel, true, "so.nessa.app.panel"),
            ["so.nessa.app", "so.nessa.app.panel"]
        );
        assert!(clears(Role::Nessa, true, "so.nessa.app").is_empty());
        assert!(clears(Role::Panel, false, "so.nessa.app.panel").is_empty());
    }

    #[test]
    fn spec_permgrant_014_either_app_clears_the_helpers_own_entry() {
        let clears = |role, is_bundled, identifier| {
            entries_it_clears(Holder::MessagesHelper, role, is_bundled, identifier)
        };
        for (role, identifier) in [
            (Role::Panel, "so.nessa.app.panel"),
            (Role::Nessa, "so.nessa.app"),
        ] {
            assert_eq!(clears(role, true, identifier), ["so.nessa.app.messages"]);
            assert!(clears(role, false, identifier).is_empty());
        }
    }
}
