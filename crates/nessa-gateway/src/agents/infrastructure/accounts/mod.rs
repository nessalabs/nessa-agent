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

/// Open or create the store. In alpha an older store is reset, not
/// migrated: it is deleted and made again at the current version, so its
/// accounts are gone and the start sweeps their folders. A file at a newer
/// or unknown version is refused and left as it was.
pub fn open(path: &Path) -> Result<Connection, OpenError> {
    let schema = Schema::new(include_str!("schema.sql"))?;
    match nessa_local_database::open(path, &schema) {
        Err(OpenError::Version { found, expected }) if found > 0 && found < i64::from(expected) => {
            reset(path)?;
            nessa_local_database::open(path, &schema)
        }
        opened => opened,
    }
}

/// Deletes the store's file and any journal it left, through its own
/// folder, so no link above it can send the removal elsewhere.
fn reset(path: &Path) -> Result<(), OpenError> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(OpenError::File(std::io::ErrorKind::NotFound.into()));
    };
    let mut journal = name.to_owned();
    journal.push("-journal");
    for file in [name.to_owned(), journal] {
        match nessa_local_storage::remove_file_beneath(folder, Path::new(&file)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(OpenError::File(error))
            }
            _ => {}
        }
    }
    Ok(())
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
