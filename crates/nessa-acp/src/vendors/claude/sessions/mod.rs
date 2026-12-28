//! Configures and opens a Claude harness context through shared ACP sessions.
//!
//! ```text
//! host config -> AcpBinding<Claude> -> profile -> ACP session
//!                                     |
//!                             Claude configuration checks
//! ```
//! Arrows show construction and validation. Process startup, resume, and the
//! launch-input fingerprint that identifies a restorable context remain shared
//! ACP responsibilities, not provider-specific lifecycle implementations.
//! The default session parameters send `disableAllHooks: true` and empty
//! `settingSources`. When a process start reads the switch on, that start
//! sends `CLAUDE_NATIVE_HOOKS_SETTING_SOURCES` and omits `disableAllHooks`.
//! The negotiated suppression fact stays unknown either way.
//! The account's own user settings are never loaded as a source: the host
//! forwards their provider parts as `ProviderSettings`, the variables into the
//! process (the launch's own variables win) and the session keys beside the
//! host's session settings (the host's win), so their permission rules,
//! plugins and extra directories cannot widen the approval preset.
//! `deletion` says what a successful `session/delete` means for Claude: the
//! adapter deletes the session file.
mod configuration;
mod deletion;
mod launch;
pub(crate) use launch::forwarded_environment;
#[cfg(test)]
pub(crate) use launch::output_budget;
pub(crate) mod profile;
