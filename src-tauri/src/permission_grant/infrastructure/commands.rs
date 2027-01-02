use tauri::{State, WebviewWindow};

use crate::composition::ShellDeps;
use crate::permission_grant::application::{DragFailure, GrantStatus, Opened};
use crate::permission_grant::infrastructure::wire::{
    WireDragPicture, WirePermission, WireShownView,
};
use crate::window_policy::{
    require_window_label, DESKTOP_ONLY, PERMISSION_GUIDE_AND_DESKTOP, PERMISSION_GUIDE_ONLY,
    PERMISSION_SURFACES,
};

#[tauri::command]
pub(crate) async fn permission_grant_status(
    window: WebviewWindow,
    permission: WirePermission,
    deps: State<'_, ShellDeps>,
) -> Result<GrantStatus, String> {
    require_window_label(&window, DESKTOP_ONLY)?;
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.status(permission.into()))
        .await
        .map_err(|error| format!("permission status stopped: {error}"))
}

#[tauri::command]
pub(crate) async fn permission_grant_open(
    window: WebviewWindow,
    permission: WirePermission,
    deps: State<'_, ShellDeps>,
) -> Result<Opened, String> {
    require_window_label(&window, DESKTOP_ONLY)?;
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.open(permission.into()))
        .await
        .map_err(|error| format!("permission guide stopped: {error}"))
}

#[tauri::command]
pub(crate) fn permission_grant_close(
    window: WebviewWindow,
    attempt: Option<u64>,
    deps: State<'_, ShellDeps>,
) -> Result<(), String> {
    require_window_label(&window, PERMISSION_GUIDE_AND_DESKTOP)?;
    let session = &deps.permission_grants.session;
    match attempt {
        Some(attempt) => session.close_attempt(attempt),
        None => session.close(),
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn permission_guide_drag(
    window: WebviewWindow,
    picture: Option<WireDragPicture>,
    deps: State<'_, ShellDeps>,
) -> Result<(), DragFailure> {
    require_window_label(&window, PERMISSION_GUIDE_ONLY).map_err(|_| DragFailure::NoGuideWindow)?;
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
pub(crate) fn permission_guide_view(
    window: WebviewWindow,
    deps: State<'_, ShellDeps>,
) -> Result<WireShownView, String> {
    require_window_label(&window, PERMISSION_SURFACES)?;
    Ok(deps.permission_grants.session.view().into())
}
