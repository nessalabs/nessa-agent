use crate::{
    composition::HostDependencies,
    doc_keys::application::{execute, DocKeyFailure, DocKeyRequest},
    gateway::infrastructure::GatewayReader,
};
use tauri::{State, WebviewWindow};

#[tauri::command]
pub async fn person_key(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    request: DocKeyRequest,
) -> Result<serde_json::Value, DocKeyFailure> {
    GatewayReader::of_window(window.label()).map_err(|_| DocKeyFailure::Forbidden)?;
    execute(deps.doc_keys.clone(), request).await
}
