use tauri::State;

use crate::composition::HostDependencies;
use crate::permission_grant::application::{DragFailure, GrantStatus};
use crate::permission_grant::infrastructure::wire::{
    WireDragPicture, WireGuideView, WirePermission,
};

#[tauri::command]
pub(crate) async fn permission_grant_status(
    permission: WirePermission,
    deps: State<'_, HostDependencies>,
) -> Result<GrantStatus, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.status(permission.into()))
        .await
        .map_err(|error| format!("permission status stopped: {error}"))
}

#[tauri::command]
pub(crate) async fn permission_grant_open(
    permission: WirePermission,
    deps: State<'_, HostDependencies>,
) -> Result<GrantStatus, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.open(permission.into()))
        .await
        .map_err(|error| format!("permission guide stopped: {error}"))
}

#[tauri::command]
pub(crate) fn permission_grant_close(deps: State<'_, HostDependencies>) {
    deps.permission_grants.session.close();
}

#[tauri::command]
pub(crate) fn permission_guide_drag(
    picture: Option<WireDragPicture>,
    deps: State<'_, HostDependencies>,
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
pub(crate) fn permission_guide_view(deps: State<'_, HostDependencies>) -> Option<WireGuideView> {
    deps.permission_grants
        .session
        .view()
        .map(WireGuideView::from)
}
