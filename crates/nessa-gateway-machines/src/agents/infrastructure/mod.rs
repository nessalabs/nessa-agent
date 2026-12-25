//! Asking this machine about the agents installed on it. Filesystem and
//! keychain effects live here; what the answers mean does not.
//!
//! ```text
//!   local.rs  ──asks──▶  vendors/claude/probe ─┐
//!      │  (order of sources,  vendors/codex ─┤
//!      │                      vendors/kiro ──┴─▶ credentials.rs
//!      │   what an unanswered  (each vendor's      (what a credential
//!      │   source means)        own conventions)    variable and file are)
//!      └──────────────reads a named file through────────▶
//!   launched_provider.rs ──reads──▶ agent_credentials.rs ──▶ keychain
//!   native_hooks.rs ──writes──▶ native-hooks.json and audit/native-hooks
//! ```
//!
//! The arrows point one way: an agent's module knows nothing about how its
//! answers are combined, and `local.rs` knows nothing about where any agent
//! keeps a sign-in — it is handed the path each vendor module resolved, and
//! reads it through the same shared rule they all answer by, which is the
//! second edge above. A third agent gets its own sibling module rather than a
//! branch inside an existing one.
//! The lower edge is separate from vendor sign-in discovery: it defines a
//! Nessa-owned source and the one launched provider composition builds.
//! Its macOS reader refuses any read that would require keychain UI.
/// The agent accounts store.
pub mod accounts;
mod agent_credentials;
#[cfg(target_os = "macos")]
mod agent_credentials_macos;
mod baseline_catalog;
mod caller_kinds;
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
pub use runtime_probe::LocalRuntimeProbe;
pub use vendors::{
    account_folder, account_settings, provider_credentials, runtime_notes, sign_in_provider,
    UserSettings,
};
pub use vendors::{own_sign_in, OwnSignInStatus};
