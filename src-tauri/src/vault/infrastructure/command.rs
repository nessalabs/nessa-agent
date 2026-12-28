use crate::{
    composition::{GatewayDeps, VaultDeps},
    gateway::infrastructure::{desktop_startup_wait, GatewayReader},
    vault::application::{
        biometrics::{execute_biometric, settle_biometric, BiometricCommand, BiometricRefusal},
        Command, Failure,
    },
};
use tauri::{State, WebviewWindow};
const VAULT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15);
#[tauri::command]
pub async fn vault_command(
    window: WebviewWindow,
    vault: State<'_, VaultDeps>,
    gateway: State<'_, GatewayDeps>,
    request: Command,
) -> Result<serde_json::Value, Failure> {
    ready(&window, &gateway).await?;
    let operation = request.operation;
    let remember = request.remember;
    let passphrase = request.passphrase.clone();
    let reply =
        crate::vault::application::execute(vault.vault.clone(), request, VAULT_DEADLINE).await?;
    settle_biometric(&vault.biometrics, &operation, remember, passphrase, &reply);
    Ok(reply)
}
#[tauri::command]
pub async fn vault_biometrics(
    window: WebviewWindow,
    vault: State<'_, VaultDeps>,
    gateway: State<'_, GatewayDeps>,
    request: BiometricCommand,
) -> Result<serde_json::Value, BiometricRefusal> {
    ready(&window, &gateway)
        .await
        .map_err(BiometricRefusal::Vault)?;
    execute_biometric(
        vault.vault.clone(),
        vault.biometrics.clone(),
        request,
        VAULT_DEADLINE,
    )
    .await
}
async fn ready(window: &WebviewWindow, gateway: &GatewayDeps) -> Result<(), Failure> {
    let reader = GatewayReader::of_window(window.label()).map_err(|_| Failure::Forbidden)?;
    if let Some(gateway) = &gateway.gateway {
        reader
            .ready(gateway, desktop_startup_wait())
            .await
            .map_err(|_| Failure::VaultUnavailable)?;
    }
    Ok(())
}
