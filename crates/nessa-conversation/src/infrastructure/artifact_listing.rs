use crate::application::{
    ArtifactListingStore, ChatFacets, ConversationError, ConversationFuture, FileFacet, KindsBound,
    ListedActor, ListedArtifact, Located, Marked, OpenedMark, OwedToken, Replaced, Walk, WalkOrder,
    WalkedRow,
};
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior},
    OpenError, Schema, Upgrade,
};
use nessa_types::app_identity::ExtensionAppId;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

const DEFINITION: &str = include_str!("artifact_listing.sql");

const UPGRADES: &[Upgrade] = &[
 Upgrade::new(
    3,
    "ALTER TABLE artifact_listing ADD COLUMN app TEXT CHECK (app IS NULL OR actor_kind = 'person');

INSERT INTO artifact_owed (conversation, token)
SELECT conversation, (SELECT last_token FROM listing_identity) + row_number() OVER (ORDER BY conversation)
FROM (SELECT DISTINCT conversation FROM artifact_listing
      WHERE conversation NOT IN (SELECT conversation FROM artifact_owed));

UPDATE listing_identity
SET last_token = max(last_token, (SELECT coalesce(max(token), 0) FROM artifact_owed));

PRAGMA user_version = 4;",
),
 Upgrade::new(4, "CREATE INDEX artifact_listing_artifact ON artifact_listing (artifact);

PRAGMA user_version = 5;",),
];

const BUSY: std::time::Duration = std::time::Duration::from_secs(2);

pub struct LocalArtifactListing {
    connection: Arc<Mutex<Connection>>,
}

impl LocalArtifactListing {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let schema = Schema::new(DEFINITION)?.with_upgrades(UPGRADES)?;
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

type KeptHead = (i64, String, Option<String>);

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
                        "SELECT artifact, version, digest, app FROM artifact_listing \
                         WHERE conversation = ?1",
                    )
                    .map_err(failed)?;
                let rows = statement
                    .query_map([&conversation], |row| {
                        Ok((row.get(0)?, (row.get(1)?, row.get(2)?, row.get(3)?)))
                    })
                    .map_err(failed)?
                    .collect::<Result<HashMap<_, _>, _>>()
                    .map_err(failed)?;
                rows
            };
            for artifact in kept.keys() {
                if !heads.iter().any(|head| &head.artifact == artifact) {
                    for table in ["artifact_listing", "artifact_opened"] {
                        transaction
                            .execute(
                                &format!(
                                    "DELETE FROM {table} WHERE conversation = ?1 AND artifact = ?2"
                                ),
                                params![conversation, artifact],
                            )
                            .map_err(failed)?;
                    }
                }
            }
            let changed: Vec<&ListedArtifact> = heads
                .iter()
                .filter(|head| {
                    kept.get(&head.artifact)
                        != Some(&(
                            i64::from(head.version),
                            head.digest.clone(),
                            head.app.as_ref().map(|app| app.as_str().to_owned()),
                        ))
                })
                .collect();
            if !changed.is_empty() {
                let count =
                    i64::try_from(changed.len()).map_err(|_| ConversationError::Metadata)?;
                let first = next(&transaction, "last_seq", count)?;
                for (offset, head) in (0_i64..).zip(changed) {
                    transaction
                        .execute(
                            "INSERT INTO artifact_listing (conversation, artifact, name, \
                             name_folded, media_type, size, version, digest, recorded_at_ms, \
                             actor_kind, turn, seq, recent_ms, app) \
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?9, ?13) \
                             ON CONFLICT (conversation, artifact) DO UPDATE SET \
                             name = excluded.name, name_folded = excluded.name_folded, \
                             media_type = excluded.media_type, size = excluded.size, \
                             version = excluded.version, digest = excluded.digest, \
                             recorded_at_ms = excluded.recorded_at_ms, \
                             actor_kind = excluded.actor_kind, app = excluded.app, \
                             turn = excluded.turn, seq = excluded.seq, \
                             recent_ms = max(artifact_listing.recent_ms, excluded.recent_ms)",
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
                                head.app.as_ref().map(ExtensionAppId::as_str),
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
            let rows = match walk.order {
                WalkOrder::Newest { below: None } => connection
                    .prepare_cached(NEWEST_FIRST)
                    .map_err(failed)?
                    .query_map(params![walk.person, limit], walked_row)
                    .map_err(failed)?
                    .collect::<Result<Vec<_>, _>>(),
                WalkOrder::Newest { below: Some(seq) } => connection
                    .prepare_cached(NEWEST_BELOW)
                    .map_err(failed)?
                    .query_map(params![walk.person, limit, seq], walked_row)
                    .map_err(failed)?
                    .collect::<Result<Vec<_>, _>>(),
                WalkOrder::Recent { below: None } => connection
                    .prepare_cached(RECENT_FIRST)
                    .map_err(failed)?
                    .query_map(params![walk.person, limit], walked_row)
                    .map_err(failed)?
                    .collect::<Result<Vec<_>, _>>(),
                WalkOrder::Recent { below: Some(place) } => connection
                    .prepare_cached(RECENT_BELOW)
                    .map_err(failed)?
                    .query_map(
                        params![walk.person, limit, sql_u64(place.at)?, place.seq],
                        walked_row,
                    )
                    .map_err(failed)?
                    .collect::<Result<Vec<_>, _>>(),
            };
            rows.map_err(failed)
        })
    }

    fn chat_facets(
        &self,
        name_holds: Option<String>,
        bound: KindsBound,
    ) -> ConversationFuture<'_, Option<Vec<ChatFacets>>> {
        self.run(move |connection| {
            let past = i64::try_from(bound.artifacts)
                .ok()
                .and_then(|artifacts| artifacts.checked_add(1))
                .ok_or(ConversationError::Metadata)?;
            let transaction = connection.transaction().map_err(failed)?;
            let listed: i64 = transaction
                .prepare_cached(LISTED_UP_TO)
                .map_err(failed)?
                .query_row([past], |row| row.get(0))
                .map_err(failed)?;
            if listed >= past {
                return Ok(None);
            }
            let triples = transaction
                .prepare_cached(CHAT_FACETS)
                .map_err(failed)?
                .query_map([name_holds], |row| {
                    let app: Option<String> = row.get(2)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        FileFacet {
                            media_type: row.get(1)?,
                            app: app
                                .map(|app| decoded(2, ExtensionAppId::new(app).ok()))
                                .transpose()?,
                        },
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            let mut grouped: Vec<ChatFacets> = Vec::new();
            for (conversation, facet) in triples {
                if let Some(last) = grouped.last_mut() {
                    if last.conversation == conversation {
                        last.facets.push(facet);
                        continue;
                    }
                }
                if grouped.len() == bound.chats {
                    return Ok(None);
                }
                grouped.push(ChatFacets {
                    conversation,
                    facets: vec![facet],
                });
            }
            Ok(Some(grouped))
        })
    }

    fn mark_opened(&self, mark: OpenedMark) -> ConversationFuture<'_, Marked> {
        self.run(move |connection| {
            let at = sql_u64(mark.at_ms)?;
            let forward = sql_u64(mark.forward_ms)?;
            let transaction = begin(connection)?;
            let listed: bool = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM artifact_listing \
                     WHERE conversation = ?1 AND artifact = ?2)",
                    params![mark.conversation, mark.artifact],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            if !listed {
                return Ok(Marked::NotListed);
            }
            let written = transaction
                .execute(
                    "INSERT INTO artifact_opened (person, conversation, artifact, opened_at_ms) \
                     VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT (person, conversation, artifact) DO UPDATE \
                     SET opened_at_ms = excluded.opened_at_ms \
                     WHERE excluded.opened_at_ms >= artifact_opened.opened_at_ms + ?5",
                    params![mark.person, mark.conversation, mark.artifact, at, forward],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(if written == 1 {
                Marked::Written
            } else {
                Marked::Kept
            })
        })
    }

    fn locate(&self, artifact: &str) -> ConversationFuture<'_, Option<Located>> {
        let artifact = artifact.to_owned();
        self.run(move |connection| {
            connection
                .prepare_cached(
                    "SELECT conversation, name FROM artifact_listing WHERE artifact = ?1 LIMIT 1",
                )
                .map_err(failed)?
                .query_row([artifact], |row| {
                    Ok(Located {
                        conversation: row.get(0)?,
                        name: row.get(1)?,
                    })
                })
                .optional()
                .map_err(failed)
        })
    }
}

macro_rules! newest {
    ($below:literal) => {
        concat!(
            "SELECT l.conversation, l.artifact, l.name, l.name_folded, l.media_type, l.size, ",
            "l.version, l.digest, l.recorded_at_ms, l.actor_kind, l.turn, l.seq, ",
            "max(l.recent_ms, coalesce(o.opened_at_ms, 0)), o.opened_at_ms, l.app ",
            "FROM artifact_listing l LEFT JOIN artifact_opened o ",
            "ON o.person = ?1 AND o.conversation = l.conversation AND o.artifact = l.artifact ",
            $below,
            "ORDER BY l.seq DESC LIMIT ?2",
        )
    };
}

macro_rules! recent {
    ($own:literal, $marked:literal) => {
        concat!(
            "SELECT * FROM (",
            "SELECT l.conversation, l.artifact, l.name, l.name_folded, l.media_type, l.size, ",
            "l.version, l.digest, l.recorded_at_ms, l.actor_kind, l.turn, l.seq, ",
            "l.recent_ms AS at, o.opened_at_ms, l.app ",
            "FROM artifact_listing l LEFT JOIN artifact_opened o ",
            "ON o.person = ?1 AND o.conversation = l.conversation AND o.artifact = l.artifact ",
            "WHERE (o.opened_at_ms IS NULL OR o.opened_at_ms <= l.recent_ms) ",
            $own,
            "UNION ALL ",
            "SELECT l.conversation, l.artifact, l.name, l.name_folded, l.media_type, l.size, ",
            "l.version, l.digest, l.recorded_at_ms, l.actor_kind, l.turn, l.seq, ",
            "o.opened_at_ms AS at, o.opened_at_ms, l.app ",
            "FROM artifact_opened o JOIN artifact_listing l ",
            "ON o.conversation = l.conversation AND o.artifact = l.artifact ",
            "WHERE o.person = ?1 AND o.opened_at_ms > l.recent_ms ",
            $marked,
            ") ORDER BY at DESC, seq DESC LIMIT ?2",
        )
    };
}

const LISTED_UP_TO: &str = "SELECT count(*) FROM (SELECT 1 FROM artifact_listing LIMIT ?1)";

const CHAT_FACETS: &str = concat!(
    "SELECT conversation, media_type, app FROM artifact_listing ",
    "WHERE ?1 IS NULL OR instr(name_folded, ?1) > 0 ",
    "GROUP BY conversation, media_type, app ORDER BY conversation, media_type, app",
);

const NEWEST_FIRST: &str = newest!("");
const NEWEST_BELOW: &str = newest!("WHERE l.seq < ?3 ");
const RECENT_FIRST: &str = recent!("", "");
const RECENT_BELOW: &str = recent!(
    "AND (l.recent_ms, l.seq) < (?3, ?4) ",
    "AND (o.opened_at_ms, l.seq) < (?3, ?4)"
);

fn walked_row(
    row: &nessa_local_database::rusqlite::Row<'_>,
) -> nessa_local_database::rusqlite::Result<WalkedRow> {
    let actor: String = row.get(9)?;
    let size: i64 = row.get(5)?;
    let recorded: i64 = row.get(8)?;
    let at: i64 = row.get(12)?;
    let opened: Option<i64> = row.get(13)?;
    let app: Option<String> = row.get(14)?;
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
            app: app
                .map(|app| decoded(14, ExtensionAppId::new(app).ok()))
                .transpose()?,
            turn: row.get(10)?,
        },
        at: decoded(12, u64::try_from(at).ok())?,
        opened_at_ms: opened
            .map(|opened| decoded(13, u64::try_from(opened).ok()))
            .transpose()?,
    })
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
