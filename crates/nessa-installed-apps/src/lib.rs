//! Installed static apps: the owner's private store of verified packages,
//! and the audit of every install and uninstall.
//!
//! ```text
//! apps.starter / apps.review ──▶ nessa-app-package verifier (nothing kept)
//! apps.install ──▶ InstalledApps ──▶ verify again, digest == reviewed?
//!                                      ├──▶ AppsAudit "requested"
//!                                      ├──▶ AppStore (one transaction)
//!                                      └──▶ AppsAudit "installed" | "failed"
//! apps.installed / apps.read ──▶ AppStore (bytes verified on every load)
//! apps.uninstall ──▶ InstalledApps ──▶ audit, AppStore remove, audit
//! apps.transfer* ──▶ the connection's Transfers: a package or page past one
//!     socket frame, held in parts, then named by starter / review / install
//! ```
//!
//! `AppStore` is reached through a `HeldStore`: one lock, and the way off the
//! async threads that the store's adapter supplies.
//!
//! Arrows are calls. Cedar admits every method as `credential.manage`, so
//! only the owner's own window reaches here. The gateway is the one
//! authority on what is installed: a window renders only what `apps.read`
//! hands it, and installs only the bytes whose digest it showed the owner.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod records;
pub mod store_work;
pub mod transfer;

pub use nessa_apps_core::{record, setup, source, update};
