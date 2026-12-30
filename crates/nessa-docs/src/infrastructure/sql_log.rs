use crate::application::{
    ClaimedLog, DocClock, DocLeases, DocLog, DocLogError, Draws, LogEntry, LoggedDoc, OwedRecord,
    Receipt, SavedChange,
};
use crate::domain::{
    lease_expiry, Author, AuthorKind, DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, PersonId,
    RequestId, SessionNumber, ThreadId, WorkerId, WriterId,
};
use async_trait::async_trait;
use nessa_data::{params, Dialect, Row, SqlError, SqlSchema, SqlStep, SqlStore, Tx};
use nessa_docs_core::admission::{number_from, FIRST_PERSON_NUMBER};
use nessa_docs_core::version_ledger::{OwedVersion, VersionBy};
use nessa_sync::shared_log::domain::FIRST_OUTSIDE_WRITER;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{oneshot, Semaphore};

const SQLITE_BLOCKING: usize = 4;
const POSTGRES_BLOCKING: usize = 16;
const SQLITE_WRITE_SHARDS: usize = 1;
const POSTGRES_WRITE_SHARDS: usize = 4;
const MAX_WRITE_BATCH: usize = 64;
const NUMBER_DRAWS: usize = 8;
const _: () = assert!(2 * FIRST_PERSON_NUMBER == FIRST_OUTSIDE_WRITER);

const TO_SECOND: SqlStep = SqlStep {
    from: 1,
    sqlite: "CREATE INDEX IF NOT EXISTS docs_by_dropped ON docs(dropped, doc);
PRAGMA user_version = 2;",
    postgres: "CREATE INDEX IF NOT EXISTS docs_by_dropped ON docs(dropped, doc);",
};

const TO_THIRD: SqlStep = SqlStep {
    from: 2,
    sqlite: "CREATE TABLE IF NOT EXISTS doc_leases(
    doc TEXT PRIMARY KEY,
    owner_worker TEXT NOT NULL,
    epoch INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS doc_leases_by_expiry ON doc_leases(expires_at_ms);
PRAGMA user_version = 3;",
    postgres: "CREATE TABLE IF NOT EXISTS doc_leases(
    doc text COLLATE \"C\" PRIMARY KEY,
    owner_worker text NOT NULL,
    epoch bigint NOT NULL,
    expires_at_ms bigint NOT NULL);
CREATE INDEX IF NOT EXISTS doc_leases_by_expiry ON doc_leases(expires_at_ms);",
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "live_docs",
    sqlite: "PRAGMA user_version = 3;
CREATE TABLE docs(
    doc TEXT PRIMARY KEY,
    dropped INTEGER NOT NULL CHECK(dropped IN (0, 1)),
    session INTEGER NOT NULL,
    head INTEGER NOT NULL,
    versioned INTEGER NOT NULL,
    copied INTEGER NOT NULL,
    version INTEGER NOT NULL);
CREATE INDEX docs_by_dropped ON docs(dropped, doc);
CREATE TABLE changes(
    doc TEXT NOT NULL,
    seq INTEGER NOT NULL,
    data BLOB NOT NULL,
    author_kind TEXT CHECK(author_kind IN ('person', 'agent', 'outside')),
    author_person TEXT,
    author_surface TEXT,
    author_lease TEXT,
    author_turn TEXT,
    at INTEGER NOT NULL,
    PRIMARY KEY(doc, seq));
CREATE TABLE owed(
    doc TEXT NOT NULL,
    seq INTEGER NOT NULL,
    after INTEGER NOT NULL,
    made_by TEXT NOT NULL CHECK(made_by IN ('typing', 'edit', 'replacement')),
    thread TEXT,
    at INTEGER NOT NULL,
    PRIMARY KEY(doc, seq));
CREATE TABLE writers(
    doc TEXT NOT NULL,
    writer INTEGER NOT NULL,
    person TEXT,
    PRIMARY KEY(doc, writer));
CREATE TABLE receipts(
    doc TEXT NOT NULL,
    person TEXT NOT NULL,
    request TEXT NOT NULL,
    ask TEXT NOT NULL,
    seq INTEGER NOT NULL,
    version INTEGER,
    PRIMARY KEY(doc, person, request));
CREATE INDEX receipts_by_seq ON receipts(doc, seq);
CREATE TABLE doc_leases(
    doc TEXT PRIMARY KEY,
    owner_worker TEXT NOT NULL,
    epoch INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL);
CREATE INDEX doc_leases_by_expiry ON doc_leases(expires_at_ms);",
    postgres: "CREATE TABLE docs(
    doc text COLLATE \"C\" PRIMARY KEY,
    dropped bigint NOT NULL CHECK(dropped IN (0, 1)),
    session bigint NOT NULL,
    head bigint NOT NULL,
    versioned bigint NOT NULL,
    copied bigint NOT NULL,
    version bigint NOT NULL);
CREATE INDEX docs_by_dropped ON docs(dropped, doc);
CREATE TABLE changes(
    doc text NOT NULL,
    seq bigint NOT NULL,
    data bytea NOT NULL,
    author_kind text CHECK(author_kind IN ('person', 'agent', 'outside')),
    author_person text,
    author_surface text,
    author_lease text,
    author_turn text,
    at bigint NOT NULL,
    PRIMARY KEY(doc, seq));
CREATE TABLE owed(
    doc text NOT NULL,
    seq bigint NOT NULL,
    after bigint NOT NULL,
    made_by text NOT NULL CHECK(made_by IN ('typing', 'edit', 'replacement')),
    thread text,
    at bigint NOT NULL,
    PRIMARY KEY(doc, seq));
CREATE TABLE writers(
    doc text NOT NULL,
    writer bigint NOT NULL,
    person text,
    PRIMARY KEY(doc, writer));
CREATE TABLE receipts(
    doc text NOT NULL,
    person text NOT NULL,
    request text NOT NULL,
    ask text NOT NULL,
    seq bigint NOT NULL,
    version bigint,
    PRIMARY KEY(doc, person, request));
CREATE INDEX receipts_by_seq ON receipts(doc, seq);
CREATE TABLE doc_leases(
    doc text COLLATE \"C\" PRIMARY KEY,
    owner_worker text NOT NULL,
    epoch bigint NOT NULL,
    expires_at_ms bigint NOT NULL);
CREATE INDEX doc_leases_by_expiry ON doc_leases(expires_at_ms);",
    steps: &[TO_SECOND, TO_THIRD],
};

struct PendingWrite {
    doc: String,
    session: SessionNumber,
    entry: LogEntry,
    reply: oneshot::Sender<Result<(), DocLogError>>,
}

#[derive(Default)]
struct WriteShardState {
    pending: VecDeque<PendingWrite>,
    flushing: bool,
}

#[derive(Clone)]
pub struct SqlDocLog {
    store: SqlStore,
    draws: Arc<dyn Draws>,
    blocking: Arc<Semaphore>,
    write_shards: Arc<[Mutex<WriteShardState>]>,
    lease_guard: Option<(WorkerId, Arc<dyn DocClock>)>,
}

struct Failure(DocLogError);

impl From<SqlError> for Failure {
    fn from(error: SqlError) -> Self {
        Self(match error {
            SqlError::Deposed => DocLogError::Superseded,
            SqlError::Conversion(detail) => DocLogError::Corrupt(detail),
            other => DocLogError::Unavailable(other.to_string()),
        })
    }
}

fn shard_index(doc: &str, shard_count: usize) -> usize {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in doc.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash as usize) % shard_count
}

impl SqlDocLog {
    pub fn new(store: SqlStore, draws: Arc<dyn Draws>) -> Self {
        let (blocking, shard_count) = match store.dialect() {
            Dialect::Postgres => (POSTGRES_BLOCKING, POSTGRES_WRITE_SHARDS),
            Dialect::Sqlite => (SQLITE_BLOCKING, SQLITE_WRITE_SHARDS),
        };
        let write_shards: Vec<Mutex<WriteShardState>> = (0..shard_count)
            .map(|_| Mutex::new(WriteShardState::default()))
            .collect();
        Self {
            store,
            draws,
            blocking: Arc::new(Semaphore::new(blocking)),
            write_shards: Arc::from(write_shards),
            lease_guard: None,
        }
    }

    pub fn with_lease_guard(mut self, worker: WorkerId, clock: Arc<dyn DocClock>) -> Self {
        self.lease_guard = Some((worker, clock));
        self
    }

    fn lease_check(&self) -> Option<(String, u64)> {
        self.lease_guard
            .as_ref()
            .map(|(worker, clock)| (worker.as_str().to_owned(), clock.now_ms()))
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, DocLogError> {
        let unavailable = |detail: String| DocLogError::Unavailable(detail);
        let permit = self.blocking.clone().acquire_owned().await;
        let permit = permit.map_err(|error| unavailable(error.to_string()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| unavailable(error.to_string()))?
        .map_err(|Failure(error)| error)
    }

    async fn enqueue_write(
        &self,
        doc: &DocId,
        session: SessionNumber,
        entry: LogEntry,
    ) -> Result<(), DocLogError> {
        let doc = doc.to_string();
        let shard_idx = shard_index(&doc, self.write_shards.len());
        let (tx, rx) = oneshot::channel();
        let should_spawn = {
            let mut state = self.write_shards[shard_idx]
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            state.pending.push_back(PendingWrite {
                doc,
                session,
                entry,
                reply: tx,
            });
            if state.flushing {
                false
            } else {
                state.flushing = true;
                true
            }
        };
        if should_spawn {
            let log = self.clone();
            tokio::spawn(async move {
                log.flush_write_shard(shard_idx).await;
            });
        }
        rx.await
            .map_err(|_| DocLogError::Unavailable("write flusher exited".into()))?
    }

    async fn flush_write_shard(&self, shard_idx: usize) {
        struct FlushGuard<'a> {
            shard: &'a Mutex<WriteShardState>,
            armed: bool,
        }
        impl Drop for FlushGuard<'_> {
            fn drop(&mut self) {
                if self.armed {
                    let drained: Vec<PendingWrite> = {
                        let mut state = self.shard.lock().unwrap_or_else(PoisonError::into_inner);
                        state.flushing = false;
                        state.pending.drain(..).collect()
                    };
                    for item in drained {
                        let _ = item.reply.send(Err(DocLogError::Unavailable(
                            "write flusher aborted".into(),
                        )));
                    }
                }
            }
        }
        let mut guard = FlushGuard {
            shard: &self.write_shards[shard_idx],
            armed: true,
        };
        loop {
            let batch: Vec<PendingWrite> = {
                let mut state = self.write_shards[shard_idx]
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if state.pending.is_empty() {
                    state.flushing = false;
                    guard.armed = false;
                    return;
                }
                let take = state.pending.len().min(MAX_WRITE_BATCH);
                state.pending.drain(..take).collect()
            };
            self.commit_write_batch(batch).await;
        }
    }

    async fn commit_write_batch(&self, batch: Vec<PendingWrite>) {
        if batch.len() == 1 {
            let item = batch.into_iter().next().unwrap();
            let doc = item.doc;
            let session = item.session;
            let entry = item.entry;
            let lease_check = self.lease_check();
            let result = self
                .run(move |store| {
                    store.write(|tx| {
                        hold(tx, &doc, session, lease_check.as_ref())?;
                        write_entry(tx, &doc, entry)
                    })
                })
                .await;
            let _ = item.reply.send(result);
            return;
        }
        let mut replies = Vec::with_capacity(batch.len());
        let mut items = Vec::with_capacity(batch.len());
        for item in batch {
            replies.push(item.reply);
            items.push((item.doc, item.session, item.entry));
        }
        let fallback_items = items.clone();
        let lease_check = self.lease_check();
        let outcome = self
            .run(move |store| {
                store.write(|tx| {
                    let mut results = Vec::with_capacity(items.len());
                    for (doc, session, entry) in items {
                        if let Err(Failure(error)) =
                            hold(tx, &doc, session, lease_check.as_ref())
                        {
                            match error {
                                DocLogError::Superseded | DocLogError::Gone => {
                                    results.push(Err(error));
                                    continue;
                                }
                                other => return Err(Failure(other)),
                            }
                        }
                        tx.execute("SAVEPOINT write_entry_sp", &[])?;
                        match write_entry(tx, &doc, entry) {
                            Ok(()) => {
                                tx.execute("RELEASE SAVEPOINT write_entry_sp", &[])?;
                                results.push(Ok(()));
                            }
                            Err(Failure(error @ DocLogError::Corrupt(_))) => {
                                tx.execute("ROLLBACK TO SAVEPOINT write_entry_sp", &[])?;
                                tx.execute("RELEASE SAVEPOINT write_entry_sp", &[])?;
                                results.push(Err(error));
                            }
                            Err(other) => {
                                let _ = tx.execute("ROLLBACK TO SAVEPOINT write_entry_sp", &[]);
                                let _ = tx.execute("RELEASE SAVEPOINT write_entry_sp", &[]);
                                return Err(other);
                            }
                        }
                    }
                    Ok(results)
                })
            })
            .await;
        match outcome {
            Ok(results) => {
                for (reply, result) in replies.into_iter().zip(results) {
                    let _ = reply.send(result);
                }
            }
            Err(_) => {
                for (reply, (doc, session, entry)) in replies.into_iter().zip(fallback_items) {
                    let lease_check = self.lease_check();
                    let result = self
                        .run(move |store| {
                            store.write(|tx| {
                                hold(tx, &doc, session, lease_check.as_ref())?;
                                write_entry(tx, &doc, entry)
                            })
                        })
                        .await;
                    let _ = reply.send(result);
                }
            }
        }
    }

    async fn write_as<T: Send + 'static>(
        &self,
        doc: &DocId,
        session: SessionNumber,
        work: impl FnOnce(&mut dyn Tx, &str) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, DocLogError> {
        let doc = doc.to_string();
        let lease_check = self.lease_check();
        self.run(move |store| {
            store.write(|tx| {
                hold(tx, &doc, session, lease_check.as_ref())?;
                work(tx, &doc)
            })
        })
        .await
    }
}

fn corrupt(detail: impl std::fmt::Display) -> Failure {
    Failure(DocLogError::Corrupt(format!("live document log: {detail}")))
}

fn hold(
    tx: &mut dyn Tx,
    doc: &str,
    session: SessionNumber,
    lease_check: Option<&(String, u64)>,
) -> Result<(), Failure> {
    let row = tx.query_opt(
        "UPDATE docs SET session = session WHERE doc = ? RETURNING session, dropped",
        params![doc],
    )?;
    let Some(row) = row else {
        return Err(Failure(DocLogError::Superseded));
    };
    if row.get(1)? {
        return Err(Failure(DocLogError::Gone));
    }
    if row.get::<u64>(0)? != session.get() {
        return Err(Failure(DocLogError::Superseded));
    }
    if let Some((worker, now_ms)) = lease_check {
        let active = tx.query_opt(
            "SELECT 1 FROM doc_leases
             WHERE doc = ? AND owner_worker = ? AND expires_at_ms > ?",
            params![doc, worker.as_str(), *now_ms],
        )?;
        if active.is_none() {
            return Err(Failure(DocLogError::Superseded));
        }
    }
    Ok(())
}

fn author_columns(author: Option<&Author>) -> [Option<String>; 5] {
    let Some(author) = author else {
        return [None, None, None, None, None];
    };
    let (kind, lease, turn) = match &author.kind {
        AuthorKind::Person => ("person", None, None),
        AuthorKind::Agent { lease, turn } => ("agent", Some(lease.clone()), turn.clone()),
        AuthorKind::Outside => ("outside", None, None),
    };
    [
        Some(kind.into()),
        Some(author.person.to_string()),
        Some(author.surface.clone()),
        lease,
        turn,
    ]
}

fn read_author(row: &Row, first: usize) -> Result<Option<Author>, Failure> {
    let columns: [Option<String>; 5] = [
        row.get(first)?,
        row.get(first + 1)?,
        row.get(first + 2)?,
        row.get(first + 3)?,
        row.get(first + 4)?,
    ];
    let (kind, person, surface) = match columns {
        [None, None, None, None, None] => return Ok(None),
        [Some(kind), Some(person), Some(surface), lease, turn] => {
            let kind = match (kind.as_str(), lease, turn) {
                ("person", None, None) => AuthorKind::Person,
                ("agent", Some(lease), turn) => AuthorKind::Agent { lease, turn },
                ("outside", None, None) => AuthorKind::Outside,
                _ => return Err(corrupt("an author of no known kind")),
            };
            (kind, person, surface)
        }
        _ => return Err(corrupt("an author with no person or surface")),
    };
    Ok(Some(Author {
        kind,
        person: PersonId::new(person),
        surface,
    }))
}

fn read_change(row: &Row) -> Result<SavedChange, Failure> {
    Ok(SavedChange {
        seq: row.get(0)?,
        change: row.get(1)?,
        author: read_author(row, 2)?,
        at_ms: row.get(7)?,
    })
}

fn read_owed(row: &Row) -> Result<OwedRecord, Failure> {
    let by = match row.get::<String>(2)?.as_str() {
        "typing" => VersionBy::Typing,
        "edit" => VersionBy::Edit,
        "replacement" => VersionBy::Replacement,
        other => return Err(corrupt(format!("a version made by {other}"))),
    };
    Ok(OwedRecord {
        after: row.get(1)?,
        owed: OwedVersion {
            seq: row.get(0)?,
            by,
        },
        at_ms: row.get(3)?,
        thread: row.get::<Option<String>>(4)?.map(ThreadId::new),
    })
}

fn insert_change(tx: &mut dyn Tx, doc: &str, change: &SavedChange) -> Result<(), Failure> {
    let [kind, person, surface, lease, turn] = author_columns(change.author.as_ref());
    tx.execute(
        "INSERT INTO changes(doc, seq, data, author_kind, author_person, author_surface,
             author_lease, author_turn, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            doc,
            change.seq,
            change.change,
            kind,
            person,
            surface,
            lease,
            turn,
            change.at_ms
        ],
    )?;
    Ok(())
}

fn give_number(
    tx: &mut dyn Tx,
    draws: &dyn Draws,
    doc: &str,
    person: Option<&str>,
) -> Result<WriterId, Failure> {
    for _ in 0..NUMBER_DRAWS {
        let number = number_from(draws.draw().map_err(Failure)?, person.is_some());
        let given = tx.execute(
            "INSERT INTO writers(doc, writer, person) VALUES (?, ?, ?)
             ON CONFLICT(doc, writer) DO NOTHING",
            params![doc, number, person],
        )?;
        if given == 1 {
            return Ok(WriterId::new(number));
        }
    }
    Err(corrupt("its writer numbers ran out"))
}

fn claim(tx: &mut dyn Tx, draws: &dyn Draws, doc: &str) -> Result<ClaimedLog, Failure> {
    let row = tx.query_one(
        "INSERT INTO docs(doc, dropped, session, head, versioned, copied, version)
         VALUES (?, 0, 1, 0, 0, 0, 0)
         ON CONFLICT(doc) DO UPDATE SET session = docs.session + 1
         RETURNING dropped, session, head, versioned, copied, version",
        params![doc],
    )?;
    if row.get(0)? {
        return Err(Failure(DocLogError::Gone));
    }
    let writer = give_number(tx, draws, doc, None)?;
    let changes = tx.query(
        "SELECT seq, data, author_kind, author_person, author_surface, author_lease, author_turn,
             at
         FROM changes WHERE doc = ? ORDER BY seq",
        params![doc],
    )?;
    let owed = tx.query(
        "SELECT seq, after, made_by, at, thread FROM owed WHERE doc = ? ORDER BY seq",
        params![doc],
    )?;
    Ok(ClaimedLog {
        session: SessionNumber::new(row.get(1)?),
        writer,
        head: row.get(2)?,
        versioned: row.get(3)?,
        copied: row.get(4)?,
        version: row.get(5)?,
        owed: owed.iter().map(read_owed).collect::<Result<_, _>>()?,
        changes: changes.iter().map(read_change).collect::<Result<_, _>>()?,
    })
}

fn write_entry(tx: &mut dyn Tx, doc: &str, entry: LogEntry) -> Result<(), Failure> {
    let row = tx.query_one(
        "SELECT head, versioned, version FROM docs WHERE doc = ?",
        params![doc],
    )?;
    if entry.head != row.get::<u64>(0)? + u64::from(entry.change.is_some()) {
        return Err(corrupt("its head moved"));
    }
    let mut versioned: u64 = row.get(1)?;
    if let Some((person, request)) = &entry.request {
        tx.execute(
            "INSERT INTO receipts(doc, person, request, ask, seq, version)
             VALUES (?, ?, ?, ?, ?, ?)",
            params![
                doc,
                person.as_str(),
                request.id.as_str(),
                request.ask,
                entry.head,
                entry.answer
            ],
        )?;
    }
    if let Some(change) = entry.change {
        let change = SavedChange {
            seq: entry.head,
            change,
            author: entry.author,
            at_ms: entry.at_ms,
        };
        insert_change(tx, doc, &change)?;
    }
    for owed in entry.owes {
        let by = match owed.by {
            VersionBy::Typing => "typing",
            VersionBy::Edit => "edit",
            VersionBy::Replacement => "replacement",
        };
        let thread = match owed.by {
            VersionBy::Typing => None,
            VersionBy::Edit | VersionBy::Replacement => entry.thread.as_ref(),
        };
        tx.execute(
            "INSERT INTO owed(doc, seq, after, made_by, thread, at) VALUES (?, ?, ?, ?, ?, ?)",
            params![
                doc,
                owed.seq,
                versioned,
                by,
                thread.map(ThreadId::as_str),
                entry.at_ms
            ],
        )?;
        versioned = owed.seq;
    }
    let version = match entry.version {
        Some(version) => {
            versioned = entry.head;
            version
        }
        None => row.get(2)?,
    };
    tx.execute(
        "UPDATE docs SET head = ?, versioned = ?, version = ? WHERE doc = ?",
        params![entry.head, versioned, version, doc],
    )?;
    Ok(())
}

#[async_trait]
impl DocLog for SqlDocLog {
    async fn claim(&self, doc: &DocId) -> Result<ClaimedLog, DocLogError> {
        let doc = doc.to_string();
        let draws = self.draws.clone();
        self.run(move |store| store.write(|tx| claim(tx, &*draws, &doc)))
            .await
    }

    async fn write(
        &self,
        doc: &DocId,
        session: SessionNumber,
        entry: LogEntry,
    ) -> Result<(), DocLogError> {
        self.enqueue_write(doc, session, entry).await
    }

    async fn new_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        person: &PersonId,
    ) -> Result<WriterId, DocLogError> {
        let person = person.to_string();
        let draws = self.draws.clone();
        self.write_as(doc, session, move |tx, doc| {
            give_number(tx, &*draws, doc, Some(&person))
        })
        .await
    }

    async fn hold_outside_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        writer: WriterId,
        person: &PersonId,
    ) -> Result<PersonId, DocLogError> {
        let person = person.to_string();
        self.write_as(doc, session, move |tx, doc| {
            tx.execute(
                "INSERT INTO writers(doc, writer, person) VALUES (?, ?, ?)
                 ON CONFLICT(doc, writer) DO NOTHING",
                params![doc, writer.get(), person],
            )?;
            let row = tx.query_one(
                "SELECT person FROM writers WHERE doc = ? AND writer = ?",
                params![doc, writer.get()],
            )?;
            Ok(PersonId::new(row.get::<String>(0)?))
        })
        .await
    }

    async fn holder(&self, doc: &DocId, writer: WriterId) -> Result<Option<PersonId>, DocLogError> {
        let doc = doc.to_string();
        self.run(move |store| {
            store.read(|tx| {
                let row = tx.query_opt(
                    "SELECT person FROM writers WHERE doc = ? AND writer = ?",
                    params![doc, writer.get()],
                )?;
                let person = row.map(|row| row.get::<Option<String>>(0)).transpose()?;
                Ok(person.flatten().map(PersonId::new))
            })
        })
        .await
    }

    async fn receipt(
        &self,
        doc: &DocId,
        person: &PersonId,
        request: &RequestId,
    ) -> Result<Option<Receipt>, DocLogError> {
        let (doc, person, request) = (doc.to_string(), person.to_string(), request.to_string());
        self.run(move |store| {
            store.read(|tx| {
                let row = tx.query_opt(
                    "SELECT seq, version, ask FROM receipts
                     WHERE doc = ? AND person = ? AND request = ?",
                    params![doc, person, request],
                )?;
                row.map(|row| {
                    Ok(Receipt {
                        seq: row.get(0)?,
                        version: row.get(1)?,
                        ask: row.get(2)?,
                    })
                })
                .transpose()
            })
        })
        .await
    }

    async fn version_made(
        &self,
        doc: &DocId,
        session: SessionNumber,
        seq: u64,
        version: u32,
    ) -> Result<(), DocLogError> {
        self.write_as(doc, session, move |tx, doc| {
            let made = tx.execute(
                "DELETE FROM owed WHERE doc = ? AND seq = ?",
                params![doc, seq],
            )?;
            if made == 0 {
                return Ok(());
            }
            tx.execute(
                "UPDATE docs SET version = ? WHERE doc = ?",
                params![version, doc],
            )?;
            tx.execute(
                "UPDATE receipts SET version = ? WHERE doc = ? AND seq <= ? AND version IS NULL",
                params![version, doc, seq],
            )?;
            Ok(())
        })
        .await
    }

    async fn capped(&self, doc: &DocId, session: SessionNumber) -> Result<(), DocLogError> {
        self.write_as(doc, session, |tx, doc| {
            tx.execute(
                "UPDATE docs SET versioned = COALESCE(
                     (SELECT MIN(owed.after) FROM owed WHERE owed.doc = docs.doc), versioned)
                 WHERE doc = ?",
                params![doc],
            )?;
            tx.execute("DELETE FROM owed WHERE doc = ?", params![doc])?;
            Ok(())
        })
        .await
    }

    async fn copy(
        &self,
        doc: &DocId,
        session: SessionNumber,
        through: u64,
        kept: Vec<SavedChange>,
    ) -> Result<(), DocLogError> {
        self.write_as(doc, session, move |tx, doc| {
            let copied = tx.execute(
                "UPDATE docs SET copied = head WHERE doc = ? AND head = ?
                 AND NOT EXISTS (SELECT 1 FROM owed WHERE owed.doc = docs.doc)",
                params![doc, through],
            )?;
            if copied == 0 {
                return Err(corrupt("the copy would drop changes"));
            }
            tx.execute("DELETE FROM changes WHERE doc = ?", params![doc])?;
            kept.iter()
                .try_for_each(|change| insert_change(tx, doc, change))
        })
        .await
    }

    async fn drop_doc(&self, doc: &DocId) -> Result<(), DocLogError> {
        let doc = doc.to_string();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO docs(doc, dropped, session, head, versioned,
                         copied, version) VALUES (?, 1, 0, 0, 0, 0, 0)
                     ON CONFLICT(doc) DO UPDATE SET dropped = 1",
                    params![doc],
                )?;
                for table in ["changes", "owed", "writers", "receipts"] {
                    tx.execute(&format!("DELETE FROM {table} WHERE doc = ?"), params![doc])?;
                }
                tx.execute(
                    "UPDATE doc_leases SET expires_at_ms = 0 WHERE doc = ?",
                    params![doc],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn docs(
        &self,
        after: Option<&DocId>,
        limit: usize,
    ) -> Result<Vec<LoggedDoc>, DocLogError> {
        let after = after.map(DocId::to_string).unwrap_or_default();
        self.run(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    "SELECT doc, CASE WHEN versioned < head
                         OR EXISTS (SELECT 1 FROM owed WHERE owed.doc = docs.doc)
                         THEN 1 ELSE 0 END
                     FROM docs WHERE dropped = 0 AND doc > ? ORDER BY doc LIMIT ?",
                    params![after, limit],
                )?;
                rows.iter()
                    .map(|row| {
                        Ok(LoggedDoc {
                            doc: DocId::new(row.get::<String>(0)?),
                            unsettled: row.get(1)?,
                        })
                    })
                    .collect()
            })
        })
        .await
    }
}

struct LeaseFailure(LeaseRefusal);

impl From<SqlError> for LeaseFailure {
    fn from(error: SqlError) -> Self {
        Self(LeaseRefusal::Unavailable(error.to_string()))
    }
}

impl SqlDocLog {
    async fn run_lease<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, LeaseFailure> + Send + 'static,
    ) -> Result<T, LeaseRefusal> {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|error| LeaseRefusal::Unavailable(error.to_string()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| LeaseRefusal::Unavailable(error.to_string()))?
        .map_err(|LeaseFailure(error)| error)
    }
}

#[async_trait]
impl DocLeases for SqlDocLog {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        let expires_at_ms = lease_expiry(now_ms, ttl_ms)?;
        let doc_id = doc.clone();
        let doc_str = doc.to_string();
        let worker_id = worker.clone();
        let worker_str = worker.as_str().to_owned();
        let epoch = self
            .run_lease(move |store| {
                store.write(|tx| {
                    let row = tx.query_opt(
                        "INSERT INTO doc_leases(doc, owner_worker, epoch, expires_at_ms)
                         VALUES (?, ?, 1, ?)
                         ON CONFLICT(doc) DO UPDATE SET
                             owner_worker = excluded.owner_worker,
                             epoch = doc_leases.epoch + 1,
                             expires_at_ms = excluded.expires_at_ms
                         WHERE doc_leases.owner_worker = excluded.owner_worker
                            OR doc_leases.expires_at_ms <= ?
                         RETURNING epoch",
                        params![doc_str, worker_str, expires_at_ms, now_ms],
                    )?;
                    if let Some(row) = row {
                        let raw: u64 = row.get(0)?;
                        return LeaseEpoch::new(raw).ok_or_else(|| {
                            LeaseFailure(LeaseRefusal::Unavailable(
                                "stored lease epoch is zero".into(),
                            ))
                        });
                    }
                    let holder = tx.query_opt(
                        "SELECT owner_worker, expires_at_ms FROM doc_leases WHERE doc = ?",
                        params![doc_str],
                    )?;
                    let Some(holder) = holder else {
                        return Err(LeaseFailure(LeaseRefusal::Unavailable(
                            "lease disappeared during acquire".into(),
                        )));
                    };
                    let owner_raw: String = holder.get(0)?;
                    let owner = WorkerId::new(&owner_raw).map_err(|error| {
                        LeaseFailure(LeaseRefusal::Unavailable(error.to_string()))
                    })?;
                    let held_until: u64 = holder.get(1)?;
                    Err(LeaseFailure(LeaseRefusal::HeldByOther {
                        owner,
                        expires_at_ms: held_until,
                    }))
                })
            })
            .await?;
        Ok(DocLeaseGrant::new(doc_id, worker_id, epoch, expires_at_ms))
    }

    async fn renew(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        let expires_at_ms = lease_expiry(now_ms, ttl_ms)?;
        let doc_id = doc.clone();
        let doc_str = doc.to_string();
        let worker_id = worker.clone();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.write(|tx| {
                let updated = tx.execute(
                    "UPDATE doc_leases SET expires_at_ms = ?
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > ?",
                    params![expires_at_ms, doc_str, worker_str, epoch_raw, now_ms],
                )?;
                if updated == 1 {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await?;
        Ok(DocLeaseGrant::new(doc_id, worker_id, epoch, expires_at_ms))
    }

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        let doc_str = doc.to_string();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.write(|tx| {
                let updated = tx.execute(
                    "UPDATE doc_leases SET expires_at_ms = 0
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > 0",
                    params![doc_str, worker_str, epoch_raw],
                )?;
                if updated == 1 {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await
    }

    async fn verify(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
    ) -> Result<(), LeaseRefusal> {
        let doc_str = doc.to_string();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.read(|tx| {
                let active = tx.query_opt(
                    "SELECT 1 FROM doc_leases
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > ?",
                    params![doc_str, worker_str, epoch_raw, now_ms],
                )?;
                if active.is_some() {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await
    }
}
