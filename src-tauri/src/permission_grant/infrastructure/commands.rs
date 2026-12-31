use tauri::State;

use crate::composition::ShellDeps;
use crate::permission_grant::application::{DragFailure, GrantStatus, Opened};
use crate::permission_grant::infrastructure::wire::{
    WireDragPicture, WirePermission, WireShownView,
};

#[tauri::command]
pub(crate) async fn permission_grant_status(
    permission: WirePermission,
    deps: State<'_, ShellDeps>,
) -> Result<GrantStatus, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.status(permission.into()))
        .await
        .map_err(|error| format!("permission status stopped: {error}"))
}

#[tauri::command]
pub(crate) async fn permission_grant_open(
    permission: WirePermission,
    deps: State<'_, ShellDeps>,
) -> Result<Opened, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.open(permission.into()))
        .await
        .map_err(|error| format!("permission guide stopped: {error}"))
}

#[tauri::command]
pub(crate) fn permission_grant_close(attempt: Option<u64>, deps: State<'_, ShellDeps>) {
    let session = &deps.permission_grants.session;
    match attempt {
        Some(attempt) => session.close_attempt(attempt),
        None => session.close(),
    }
}

#[tauri::command]
pub(crate) fn permission_guide_drag(
    picture: Option<WireDragPicture>,
    deps: State<'_, ShellDeps>,
) -> Result<(), DragFailure> {
    let grants = &deps.permission_grants;
    let picture = picture.and_then(|wire| {
        let picture = wire.picture();
        if picture.is_none() {
            tracing::warn!("permission guide drag picture refused; dragging the app icon");
        }
        picture
    });
    grants.session.drag(grants.drag.as_ref(), picture.as_ref())
}

#[tauri::command]
pub(crate) fn permission_guide_view(deps: State<'_, ShellDeps>) -> WireShownView {
    deps.permission_grants.session.view().into()
}
