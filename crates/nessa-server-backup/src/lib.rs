#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod backup;
mod backup_output;
mod backup_verification;
mod restore_command;
mod restore_planning;
pub mod serving_restore;
mod stress_restore;

pub use backup_verification::run_backup_verifier;
pub use restore_command::{
    preparation_for, run_backup_restore, startup_authority, GatewayDeferredOpen,
};
pub use restore_planning::run_restore_planner;
pub use serving_restore::{
    bind_installed_owner, bind_restored_owner, exclude_deleted_streams,
    install_serving_stores_audited, merge_published_session, restore_install_matches,
    settle_restored_artifacts, Merged,
};

#[cfg(any(test, feature = "test-support"))]
pub use serving_restore::install_serving_stores;

#[cfg(test)]
pub(crate) use nessa_conversation_stores::conversation_test_support;

#[cfg(test)]
#[path = "../tests/backup/restore.rs"]
mod backup_restore_tests;
