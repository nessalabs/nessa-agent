mod commands;
#[cfg(any(target_os = "macos", all(test, unix)))]
mod host_ownership;
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod reconciliation_audit;
mod reconciliation_ids;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod retirement;
mod selection;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported;
pub use commands::{
    __cmd__gateway_startup, __cmd__retry_gateway_startup, __cmd__runtime_copy,
    __tauri_command_name_gateway_startup, __tauri_command_name_retry_gateway_startup,
    __tauri_command_name_runtime_copy, gateway_startup, retry_gateway_startup, runtime_copy,
    startup_events,
};
pub(crate) use commands::{
    current_startup, desktop_startup_wait, retry_for_panel, GatewayReader, GatewayUnread,
};
pub use selection::{current, platform_context, reconciliation_audit, reconciliation_ids};
