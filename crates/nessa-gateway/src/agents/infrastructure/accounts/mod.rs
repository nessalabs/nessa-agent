//! The agent accounts store: rows, each person's default per agent, and the
//! durable record of every process admitted on an account. The account
//! registry is its only writer (docs/design/agent-accounts.md).

use nessa_local_database::rusqlite::Connection;
use nessa_local_database::{OpenError, Schema};
use std::path::{Path, PathBuf};

/// Beside the gateway's other local stores.
pub fn agent_accounts_path(namespace: &Path) -> PathBuf {
    namespace
        .join("agent-accounts")
        .join("agent-accounts.sqlite3")
}

/// Open or create the store. A file at another version is refused and left
/// as it was.
pub fn open(path: &Path) -> Result<Connection, OpenError> {
    nessa_local_database::open(path, &Schema::new(include_str!("schema.sql"))?)
}

mod cedar;
pub use cedar::CedarAgentAccountPolicy;
mod keys;
pub use keys::KeychainAccountKeys;
mod registry;
pub use registry::{
    DiskAccountFolders, RandomAccountIds, SqliteAgentAccounts, SystemProcessGroups,
};

#[cfg(test)]
mod tests;
