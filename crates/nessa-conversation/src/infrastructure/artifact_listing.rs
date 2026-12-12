//! The Library's listing in its own private SQLite file
//! (`artifact-listing.sqlite3`, `artifact_listing.sql`).
//!
//! It is a cache of the session snapshots, so it is not carried across
//! builds or backups: a file of another version, or one SQLite cannot read,
//! is removed and made again, and the gateway then seeds it, marking every
//! chat owed before anything reads it.

use crate::application::{
    ArtifactListingStore, ConversationError, ConversationFuture, ListedArtifact, OwedToken,
    Replaced,
};
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

const DEFINITION: &str = include_str!("artifact_listing.sql");

/// Longest a write waits for another connection's lock on the file.
const BUSY: std::time::Duration = std::time::Duration::from_secs(2);

/// The listing's rows and owed marks, one connection held one call at a
/// time, off the async runtime.
pub struct LocalArtifactListing {
    connection: Arc<Mutex<Connection>>,
}

impl LocalArtifactListing {
    /// Open the file at `path`, in a private directory owned by this OS
    /// user. A file that is absent, of another version, or unreadable is
    /// made new, unseeded.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let schema = Schema::new(DEFINITION)?;
        let connection = match nessa_local_database::open(path, &schema) {
            Err(OpenError::Version { .. } | OpenError::Unreadable(_) | OpenError::Damaged(_)) => {
                tracing::info!(
                    path = %path.display(),
                    "the Library listing file is from another build or unreadable; making it again"
                );
                remove_database(path).map_err(OpenError::File)?;
                nessa_local_database::open(path, &schema)?
            }
            opened => opened?,
        };
        // A reader outside the gateway (an eval story) can hold the file's
        // shared lock for a moment; a write waits it out instead of refusing
        // the save it marks owed for.
        connection
            .busy_timeout(BUSY)
            .map_err(|error| OpenError::File(std::io::Error::other(error)))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// The file's incarnation: a new one each time it is made.
    pub fn incarnation(&self) -> Result<String, ConversationError> {
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connection
            .query_row("SELECT incarnation FROM listing_identity", [], |row| {
                row.get(0)
            })
            .map_err(failed)
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, ConversationError> + Send + 'static,
    ) -> ConversationFuture<'_, T> {
        let connection = self.connection.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                work(&mut connection)
            })
            .await
            .map_err(|_| ConversationError::Metadata)?
        })
    }
}

/// Remove the database file and the rollback journal SQLite may have left
/// beside it; an absent one is no error.
fn remove_database(path: &Path) -> std::io::Result<()> {
    let mut journal = path.as_os_str().to_owned();
    journal.push("-journal");
    for file in [path.as_os_str().to_owned(), journal] {
        match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn failed(error: nessa_local_database::rusqlite::Error) -> ConversationError {
    tracing::warn!(%error, "the Library listing store did not answer");
    ConversationError::Metadata
}

fn begin(connection: &mut Connection) -> Result<Transaction<'_>, ConversationError> {
    connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)
}

/// The next value of one of the file's sequences, inside `transaction`.
fn next(transaction: &Transaction<'_>, column: &str, by: i64) -> Result<i64, ConversationError> {
    let last: i64 = transaction
        .query_row(
            &format!("UPDATE listing_identity SET {column} = {column} + ?1 RETURNING {column}"),
            [by],
            |row| row.get(0),
        )
        .map_err(failed)?;
    Ok(last - by + 1)
}

fn sql_u64(value: u64) -> Result<i64, ConversationError> {
    i64::try_from(value).map_err(|_| ConversationError::Metadata)
}

/// What a kept row says about its head: version and digest.
type KeptHead = (i64, String);

impl ArtifactListingStore for LocalArtifactListing {
    fn owe(&self, conversation: &str) -> ConversationFuture<'_, OwedToken> {
        let conversation = conversation.to_owned();
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let token = next(&transaction, "last_token", 1)?;
            transaction
                .execute(
                    "INSERT INTO artifact_owed (conversation, token) VALUES (?1, ?2) \
                     ON CONFLICT (conversation) DO UPDATE SET token = excluded.token",
                    params![conversation, token],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(OwedToken(token))
        })
    }

    fn owed_token(&self, conversation: &str) -> ConversationFuture<'_, Option<OwedToken>> {
        let conversation = conversation.to_owned();
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT token FROM artifact_owed WHERE conversation = ?1",
                    [conversation],
                    |row| row.get(0).map(OwedToken),
                )
                .optional()
                .map_err(failed)
        })
    }

    fn owed(&self) -> ConversationFuture<'_, Vec<String>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare("SELECT conversation FROM artifact_owed ORDER BY token")
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| row.get(0))
                .map_err(failed)?
                .collect::<Result<Vec<String>, _>>()
                .map_err(failed)?;
            Ok(rows)
        })
    }

    fn replace(
        &self,
        conversation: &str,
        heads: Vec<ListedArtifact>,
        token: OwedToken,
    ) -> ConversationFuture<'_, Replaced> {
        let conversation = conversation.to_owned();
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let kept: HashMap<String, KeptHead> = {
                let mut statement = transaction
                    .prepare(
                        "SELECT artifact, version, digest FROM artifact_listing \
                         WHERE conversation = ?1",
                    )
                    .map_err(failed)?;
                let rows = statement
                    .query_map([&conversation], |row| {
                        Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
                    })
                    .map_err(failed)?
                    .collect::<Result<HashMap<_, _>, _>>()
                    .map_err(failed)?;
                rows
            };
            // A row whose artifact the snapshot no longer publishes goes.
            for artifact in kept.keys() {
                if !heads.iter().any(|head| &head.artifact == artifact) {
                    transaction
                        .execute(
                            "DELETE FROM artifact_listing WHERE conversation = ?1 AND artifact = ?2",
                            params![conversation, artifact],
                        )
                        .map_err(failed)?;
                }
            }
            // An unchanged head keeps its row and seq; a changed one takes
            // the next seq, in the order the snapshot published them.
            let changed: Vec<&ListedArtifact> = heads
                .iter()
                .filter(|head| {
                    kept.get(&head.artifact)
                        != Some(&(i64::from(head.version), head.digest.clone()))
                })
                .collect();
            if !changed.is_empty() {
                let count = i64::try_from(changed.len()).map_err(|_| ConversationError::Metadata)?;
                let first = next(&transaction, "last_seq", count)?;
                for (offset, head) in (0_i64..).zip(changed) {
                    transaction
                        .execute(
                            "INSERT INTO artifact_listing (conversation, artifact, name, \
                             name_folded, media_type, size, version, digest, recorded_at_ms, \
                             actor_kind, turn, seq) \
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) \
                             ON CONFLICT (conversation, artifact) DO UPDATE SET \
                             name = excluded.name, name_folded = excluded.name_folded, \
                             media_type = excluded.media_type, size = excluded.size, \
                             version = excluded.version, digest = excluded.digest, \
                             recorded_at_ms = excluded.recorded_at_ms, \
                             actor_kind = excluded.actor_kind, turn = excluded.turn, \
                             seq = excluded.seq",
                            params![
                                conversation,
                                head.artifact,
                                head.name,
                                head.name_folded,
                                head.media_type,
                                sql_u64(head.size)?,
                                head.version,
                                head.digest,
                                sql_u64(head.recorded_at_ms)?,
                                head.actor.as_str(),
                                head.turn,
                                first + offset,
                            ],
                        )
                        .map_err(failed)?;
                }
            }
            let cleared = transaction
                .execute(
                    "DELETE FROM artifact_owed WHERE conversation = ?1 AND token = ?2",
                    params![conversation, token.0],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(if cleared == 1 {
                Replaced::Cleared
            } else {
                Replaced::StillOwed
            })
        })
    }

    fn seed(&self, conversations: Vec<String>) -> ConversationFuture<'_, bool> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let seeded: bool = transaction
                .query_row("SELECT seeded = 1 FROM listing_identity", [], |row| {
                    row.get(0)
                })
                .map_err(failed)?;
            if seeded {
                return Ok(false);
            }
            for conversation in conversations {
                let token = next(&transaction, "last_token", 1)?;
                transaction
                    .execute(
                        "INSERT INTO artifact_owed (conversation, token) VALUES (?1, ?2) \
                         ON CONFLICT (conversation) DO UPDATE SET token = excluded.token",
                        params![conversation, token],
                    )
                    .map_err(failed)?;
            }
            transaction
                .execute("UPDATE listing_identity SET seeded = 1", [])
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(true)
        })
    }

    fn owe_listed(&self, conversations: Vec<String>) -> ConversationFuture<'_, usize> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            let mut marked = 0;
            for conversation in conversations {
                let listed: bool = transaction
                    .query_row(
                        "SELECT EXISTS (SELECT 1 FROM artifact_listing WHERE conversation = ?1)",
                        [&conversation],
                        |row| row.get(0),
                    )
                    .map_err(failed)?;
                if !listed {
                    continue;
                }
                let token = next(&transaction, "last_token", 1)?;
                transaction
                    .execute(
                        "INSERT INTO artifact_owed (conversation, token) VALUES (?1, ?2) \
                         ON CONFLICT (conversation) DO UPDATE SET token = excluded.token",
                        params![conversation, token],
                    )
                    .map_err(failed)?;
                marked += 1;
            }
            transaction.commit().map_err(failed)?;
            Ok(marked)
        })
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/artifact_listing_store.rs"]
mod tests;
