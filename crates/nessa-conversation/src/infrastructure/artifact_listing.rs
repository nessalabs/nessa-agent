use crate::application::{
    ArtifactListingStore, ConversationError, ConversationFuture, ListedActor, ListedArtifact,
    OwedToken, Replaced, Walk, WalkedRow,
};
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

const DEFINITION: &str = include_str!("artifact_listing.sql");

const BUSY: std::time::Duration = std::time::Duration::from_secs(2);

pub struct LocalArtifactListing {
    connection: Arc<Mutex<Connection>>,
}

impl LocalArtifactListing {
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
        connection
            .busy_timeout(BUSY)
            .map_err(|error| OpenError::File(std::io::Error::other(error)))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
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

    fn owed_first(&self, limit: usize) -> ConversationFuture<'_, Vec<String>> {
        self.run(move |connection| {
            let limit = i64::try_from(limit).map_err(|_| ConversationError::Metadata)?;
            let mut statement = connection
                .prepare("SELECT conversation FROM artifact_owed ORDER BY token LIMIT ?1")
                .map_err(failed)?;
            let rows = statement
                .query_map([limit], |row| row.get(0))
                .map_err(failed)?
                .collect::<Result<Vec<String>, _>>()
                .map_err(failed)?;
            Ok(rows)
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

    fn incarnation(&self) -> ConversationFuture<'_, String> {
        self.run(|connection| {
            connection
                .query_row("SELECT incarnation FROM listing_identity", [], |row| {
                    row.get(0)
                })
                .map_err(failed)
        })
    }

    fn walk(&self, walk: Walk) -> ConversationFuture<'_, Vec<WalkedRow>> {
        self.run(move |connection| {
            let limit = i64::try_from(walk.limit).map_err(|_| ConversationError::Metadata)?;
            let mut statement = connection
                .prepare(
                    "SELECT conversation, artifact, name, name_folded, media_type, size, version, \
                     digest, recorded_at_ms, actor_kind, turn, seq FROM artifact_listing \
                     WHERE (?1 IS NULL OR seq < ?1) ORDER BY seq DESC LIMIT ?2",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![walk.below, limit], |row| {
                    let actor: String = row.get(9)?;
                    let size: i64 = row.get(5)?;
                    let recorded: i64 = row.get(8)?;
                    Ok(WalkedRow {
                        conversation: row.get(0)?,
                        seq: row.get(11)?,
                        artifact: ListedArtifact {
                            artifact: row.get(1)?,
                            name: row.get(2)?,
                            name_folded: row.get(3)?,
                            media_type: row.get(4)?,
                            size: decoded(5, u64::try_from(size).ok())?,
                            version: row.get(6)?,
                            digest: row.get(7)?,
                            recorded_at_ms: decoded(8, u64::try_from(recorded).ok())?,
                            actor: decoded(9, ListedActor::parse(&actor))?,
                            turn: row.get(10)?,
                        },
                    })
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            Ok(rows)
        })
    }
}

fn decoded<T>(column: usize, value: Option<T>) -> nessa_local_database::rusqlite::Result<T> {
    value.ok_or_else(|| {
        nessa_local_database::rusqlite::Error::FromSqlConversionFailure(
            column,
            nessa_local_database::rusqlite::types::Type::Integer,
            "listing column out of range".into(),
        )
    })
}

#[cfg(test)]
#[path = "../../tests/conversation/artifact_listing_store.rs"]
mod tests;
