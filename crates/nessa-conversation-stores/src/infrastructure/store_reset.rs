//! Start the conversations folder again when a store is older than any this
//! build can carry forward, and leave it alone when any is newer
//! (docs/state/services/storage/conversation-store-reset.md).

use nessa_local_database::rusqlite::{Connection, OpenFlags};
use nessa_local_database::{OpenError, Schema};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The metadata and channels files inside `root`, the conversations folder.
pub const METADATA_FILE: &str = "metadata.sqlite3";
pub const CHANNELS_FILE: &str = "channels.sqlite3";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    Absent,
    Older,
    Usable,
    Newer,
}

/// Whether the conversations folder at `root` was started again: every file
/// in it moved aside in one rename and removed, because a store is older than
/// its upgrades reach and none is newer. A newer store leaves the folder as it is; opening it
/// then refuses with the version it found. A folder moved aside by an
/// earlier start that stopped part way is removed first.
pub fn reset_older_stores(root: &Path) -> io::Result<bool> {
    let aside = aside(root)?;
    remove_if_present(&aside)?;
    let found = [
        found(&root.join(METADATA_FILE), super::store::schema())?,
        found(&root.join(CHANNELS_FILE), super::channels::schema())?,
    ];
    if found.contains(&Found::Newer) || !found.contains(&Found::Older) {
        return Ok(false);
    }
    std::fs::rename(root, &aside)?;
    std::fs::remove_dir_all(&aside)?;
    Ok(true)
}

fn aside(root: &Path) -> io::Result<PathBuf> {
    let name = root.file_name().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "conversations folder has no name")
    })?;
    let mut aside = name.to_owned();
    aside.push(".reset");
    Ok(root.with_file_name(aside))
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn found(path: &Path, schema: Result<Schema, OpenError>) -> io::Result<Found> {
    if !path.is_file() {
        return Ok(Found::Absent);
    }
    let schema = schema.map_err(io::Error::other)?;
    let expected = i64::from(schema.version());
    // Read only the version, opening nothing for writing: anything this
    // cannot read is for the store's own open to answer.
    let version = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(
        |connection| {
            connection.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        },
    );
    Ok(match version {
        Ok(found) if found > 0 && found < expected && !schema.upgrades(found) => Found::Older,
        Ok(found) if found > expected => Found::Newer,
        _ => Found::Usable,
    })
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/store_reset.rs"]
mod tests;
