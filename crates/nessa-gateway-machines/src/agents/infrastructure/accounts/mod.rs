use nessa_data::local::rusqlite::Connection;
use nessa_data::local::{OpenError, Schema};
use std::path::{Path, PathBuf};

pub fn agent_accounts_path(namespace: &Path) -> PathBuf {
    namespace
        .join("agent-accounts")
        .join("agent-accounts.sqlite3")
}

fn schema() -> Result<Schema, OpenError> {
    Schema::new(include_str!("schema.sql"))
}

pub fn open(path: &Path) -> Result<Connection, OpenError> {
    nessa_data::local::open(path, &schema()?)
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
