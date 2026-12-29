pub mod accounts;
mod agent_credentials;
#[cfg(target_os = "macos")]
mod agent_credentials_macos;
mod baseline_catalog;
mod command_records;
pub(in crate::agents) mod credentials;
mod enablement_audit;
mod launch_sources;
mod launched_credentials;
#[cfg(unix)]
pub(crate) mod launched_provider;
mod local;
mod login_shell;
pub use login_shell::AccountLoginShell;
mod native_hooks;
#[cfg(unix)]
mod runtime_probe;
mod update_audit;
pub(crate) mod vendors;
pub use agent_credentials::LocalAgentCredentials;
pub use enablement_audit::DurableEnablementAudit;
pub use launch_sources::{DurableLaunchSourceAudit, LaunchSourceError, LaunchSourcePreferences};
pub use launched_credentials::LaunchedAgentCredentials;
#[cfg(unix)]
pub use launched_provider::{current_credentials, Launch, LaunchedProvider};
pub use local::{AgentLaunchFiles, LocalAgentProbe};
pub use native_hooks::NativeHooksPreferences;
#[cfg(unix)]
pub use runtime_probe::{LocalRuntimeProbe, LocalRuntimeUpdater};
pub use update_audit::DurableUpdateAudit;
pub use vendors::{
    account_folder, account_settings, provider_credentials, runtime_notes, sign_in_provider,
    UserSettings,
};
pub use vendors::{own_sign_in, OwnSignInStatus};
