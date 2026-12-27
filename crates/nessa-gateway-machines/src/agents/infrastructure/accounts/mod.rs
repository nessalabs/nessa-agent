use nessa_data::local::rusqlite::Connection;
use nessa_data::local::{OpenError, Schema};
use std::path::{Path, PathBuf};

pub fn agent_accounts_path(namespace: &Path) -> PathBuf {
    namespace
        .join("agent-accounts")
        .join("agent-accounts.sqlite3")
}

fn schema() -> Result<Schema, OpenError> {
    Schema::new(include_str!("schema.sql"))?.starting_again_before(3)
}

pub fn open(path: &Path) -> Result<Connection, OpenError> {
    let schema = schema()?;
    match nessa_data::local::open(path, &schema) {
        Err(OpenError::Version { found, .. }) if schema.starts_again(found) => {
            reset(path)?;
            nessa_data::local::open(path, &schema)
        }
        opened => opened,
    }
}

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
pub use registry::{
    DiskAccountFolders, RandomAccountIds, SqliteAgentAccounts, SystemProcessGroups,
};

#[cfg(test)]
mod tests;
