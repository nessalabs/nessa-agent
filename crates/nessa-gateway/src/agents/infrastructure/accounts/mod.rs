//! The agent accounts store: rows, each person's default per agent, and the
//! durable record of every process admitted on an account. The account
//! registry is its only writer (docs/design/agent-accounts.md).

use nessa_local_database::rusqlite::Connection;
use nessa_local_database::{OpenError, Schema, Upgrade};
use std::path::{Path, PathBuf};

/// Beside the gateway's other local stores.
pub fn agent_accounts_path(namespace: &Path) -> PathBuf {
    namespace
        .join("agent-accounts")
        .join("agent-accounts.sqlite3")
}

/// The steps that bring an older store to the current version, keeping every
/// row. Version 1 has no account keys: its step adds `key_set` as 0 to every
/// row and lets the change log take key changes. Version 2 has no removal:
/// its step lets the change log take a removal and its sign-out outcome.
static UPGRADES: [Upgrade; 2] = [
    Upgrade::new(1, include_str!("accounts_from_1.sql")),
    Upgrade::new(2, include_str!("accounts_from_2.sql")),
];

/// Open or create the store. An older store is upgraded in one transaction; a
/// file at any other version is refused and left as it was.
pub fn open(path: &Path) -> Result<Connection, OpenError> {
    nessa_local_database::open(
        path,
        &Schema::new(include_str!("schema.sql"))?.with_upgrades(&UPGRADES)?,
    )
}

mod cedar;
pub use cedar::CedarAgentAccountPolicy;
mod keys;
pub use keys::KeychainAccountKeys;
mod registry;
mod sign_out;
pub use registry::{
    DiskAccountFolders, RandomAccountIds, SqliteAgentAccounts, SystemProcessGroups,
};
pub use sign_out::ProcessAccountSignOut;

#[cfg(test)]
mod tests;
