//! Getting an agent's own runtime onto this machine.
//!
//! Nessa drives coding agents it does not write, and fetching one is how any of
//! them arrives.
//!
//! Opencode was the first. Its packaged profile now starts on a metered Zen
//! model and therefore requires a saved API key before launch. What remains
//! true independently of provider catalogue behavior is that telling somebody
//! to install an agent before they can use Nessa is the thing this context
//! exists to avoid, and that applies to every agent equally. See
//! `docs/adr/done/173-fetch-agent-runtimes.md`.
//!
//! A release is not always one file, and that is the other thing this context
//! learned late. Opencode's archive holds one program and nothing the program
//! needs. Codex's holds seven files, four of them programs, and the three it is
//! not launched as are found by the fourth *through the directory it sits in* —
//! a ripgrep at `../codex-path/rg`, a zsh under `../codex-resources/`. So a pin
//! names a set of files rather than one, each with what it is for, and the
//! archive's own layout is reproduced below the directory that holds one
//! artifact. `ReleaseContents` is where that set and its rules live.
//!
//! What is deliberately *not* here: keeping a runtime up to date. Nessa
//! installs the version it has tested and leaves it there. An agent that
//! updated itself underneath a tested pin would make "the version Nessa tested"
//! untrue without anything having changed on our side.
//!
//! ```text
//! composition -> infrastructure::releases_for    (which release, if any)
//!                                                 -> application::RuntimeStore
//!                                                 -> application::InstallAudit
//!                                                 -> application::InstallationDelivery
//!                                                 -> application::ReclamationAudit
//! infrastructure::ManagedRuntimes ----------------> RuntimeStore
//! infrastructure::DurableInstallAudit ------------> InstallAudit
//! infrastructure::DurableInstallationDelivery ----> InstallationDelivery
//! infrastructure::DurableReclamationAudit --------> ReclamationAudit
//! domain::PinnedRelease --------------------------> what is allowed to be installed
//!          └─ domain::ReleaseContents ------------> which files, and what each is for
//! ```
//! Arrows mean construction, calls, or "is made of". Dependencies point inward:
//! the domain knows nothing about the network or the disk, and the application
//! owns the effect ports.
// The one clock rule nessa-server holds (clippy.toml), kept here since this
// code moved out of it.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;

/// Fixtures for building releases, stores and operation ids in tests, here
/// and in nessa-server's own install tests.
#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/support.rs"]
pub mod test_support;
