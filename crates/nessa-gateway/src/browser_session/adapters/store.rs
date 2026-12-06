use crate::browser_session::{
    application::SessionStore,
    domain::value_objects::{BrowserSessionOrigin, BrowserSessionState, RemovalReason},
};
use nessa_auth::application::ports::{AccessError, PortFuture};
use nessa_auth::domain::CredentialId;
use nessa_sql::{params, Dialect, SqlError, SqlSchema, SqlStore};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tokio::sync::Semaphore;

const MAX_JOURNAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_RECORD_BYTES: usize = 1_048_576;

fn record_fits(bytes: u64) -> bool {
    bytes.saturating_add(1) <= MAX_RECORD_BYTES as u64
}

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "browser_session_records",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE records(
    sequence INTEGER PRIMARY KEY CHECK(sequence > 0),
    record TEXT NOT NULL);",
    postgres: "CREATE TABLE records(
    sequence bigint PRIMARY KEY CHECK(sequence > 0),
    record text NOT NULL);",
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Reason {
    SignIn,
    AbandonedLogin,
    RestoredAfterAbandonedLogin,
    Renewed,
    SignOut,
    IdleExpired,
    FutureRenewal,
    CredentialRevoked,
    CredentialExpired,
    InactiveMembership,
    IdentityMismatch,
    InvalidCredential,
    Replaced,
    Restored,
}
impl From<RemovalReason> for Reason {
    fn from(reason: RemovalReason) -> Self {
        match reason {
            RemovalReason::AbandonedLogin => Self::AbandonedLogin,
            RemovalReason::SignOut => Self::SignOut,
            RemovalReason::IdleExpired => Self::IdleExpired,
            RemovalReason::CredentialRevoked => Self::CredentialRevoked,
            RemovalReason::CredentialExpired => Self::CredentialExpired,
            RemovalReason::InactiveMembership => Self::InactiveMembership,
            RemovalReason::IdentityMismatch => Self::IdentityMismatch,
            RemovalReason::InvalidCredential => Self::InvalidCredential,
            RemovalReason::Restored => Self::Restored,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredSession {
    credential_id: String,
    created_at: u64,
    renewed_at: u64,
    origin: String,
    idle_expires_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends_at: Option<u64>,
}
impl TryFrom<StoredSession> for BrowserSessionState {
    type Error = AccessError;
    fn try_from(value: StoredSession) -> Result<Self, Self::Error> {
        BrowserSessionState::restore(
            CredentialId::new(value.credential_id).map_err(|_| AccessError::Unavailable)?,
            BrowserSessionOrigin::new(value.origin).ok_or(AccessError::Unavailable)?,
            value.created_at,
            value.renewed_at,
            value.idle_expires_at,
        )
        .map(|session| session.ending_at(value.ends_at))
        .ok_or(AccessError::Unavailable)
    }
}
impl From<&BrowserSessionState> for StoredSession {
    fn from(value: &BrowserSessionState) -> Self {
        Self {
            credential_id: value.credential_id().as_str().to_owned(),
            created_at: value.created_at(),
            renewed_at: value.renewed_at(),
            origin: value.origin().to_owned(),
            idle_expires_at: value.idle_expires_at(),
            ends_at: value.ends_at(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredChange {
    id: String,
    before: Option<StoredSession>,
    after: Option<StoredSession>,
    reason: Reason,
    initiator: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredRecord {
    at: u64,
    changes: Vec<StoredChange>,
}
#[derive(Clone, Debug)]
struct Change {
    id: String,
    before: Option<BrowserSessionState>,
    after: Option<BrowserSessionState>,
    reason: Reason,
    initiator: Option<CredentialId>,
}
struct Record {
    sequence: u64,
    at: u64,
    changes: Vec<Change>,
}
impl Record {
    fn stored(sequence: u64, value: StoredRecord) -> Result<Self, AccessError> {
        Ok(Self {
            sequence,
            at: value.at,
            changes: value
                .changes
                .into_iter()
                .map(|change| {
                    Ok(Change {
                        id: change.id,
                        before: change.before.map(TryInto::try_into).transpose()?,
                        after: change.after.map(TryInto::try_into).transpose()?,
                        reason: change.reason,
                        initiator: change
                            .initiator
                            .map(CredentialId::new)
                            .transpose()
                            .map_err(|_| AccessError::Unavailable)?,
                    })
                })
                .collect::<Result<_, AccessError>>()?,
        })
    }
}
impl From<&Record> for StoredRecord {
    fn from(value: &Record) -> Self {
        Self {
            at: value.at,
            changes: value
                .changes
                .iter()
                .map(|change| StoredChange {
                    id: change.id.clone(),
                    before: change.before.as_ref().map(StoredSession::from),
                    after: change.after.as_ref().map(StoredSession::from),
                    reason: change.reason.clone(),
                    initiator: change
                        .initiator
                        .as_ref()
                        .map(|value| value.as_str().to_owned()),
                })
                .collect(),
        }
    }
}
/// Why a record was not appended. Either way the caller is told
/// `Unavailable`; open alone needs the difference, because a refusal is the
/// same on every start and an I/O failure may not be.
enum CommitError {
    /// The same state refuses the same record every time: illegal, too long,
    /// or more than the journal has room for.
    Refused(&'static str),
    /// Reading the journal's length, or writing and syncing the record, failed.
    Io,
}
impl From<CommitError> for AccessError {
    fn from(_: CommitError) -> Self {
        AccessError::Unavailable
    }
}
struct State {
    sessions: BTreeMap<String, BrowserSessionState>,
    login_replacements: BTreeMap<String, Option<(String, BrowserSessionState)>>,
    sequence: u64,
    journal: Option<SqlStore>,
    journal_bytes: u64,
    max_journal_bytes: u64,
    healthy: bool,
}

#[derive(Debug)]
pub enum JournalOpenError {
    Open(nessa_sql::OpenError),
    Unreadable {
        line: Option<u64>,
        problem: &'static str,
    },
    SweepRefused {
        problem: &'static str,
    },
    Deposed,
    Unavailable,
}
impl PartialEq for JournalOpenError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Open(left), Self::Open(right)) => left.to_string() == right.to_string(),
            (
                Self::Unreadable {
                    line: left_line,
                    problem: left,
                },
                Self::Unreadable {
                    line: right_line,
                    problem: right,
                },
            ) => left_line == right_line && left == right,
            (Self::SweepRefused { problem: left }, Self::SweepRefused { problem: right }) => {
                left == right
            }
            (Self::Deposed, Self::Deposed) | (Self::Unavailable, Self::Unavailable) => true,
            _ => false,
        }
    }
}
impl std::fmt::Display for JournalOpenError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(error) => write!(output, "browser session journal: {error}"),
            Self::Unreadable {
                line: Some(line),
                problem,
            } => write!(output, "browser session journal line {line}: {problem}"),
            Self::Unreadable {
                line: None,
                problem,
            } => write!(output, "browser session journal: {problem}"),
            Self::SweepRefused { problem } => write!(
                output,
                "browser session journal cannot record retiring sessions dated in the future: {problem}"
            ),
            Self::Deposed => {
                output.write_str("browser session journal is held by a newer leader")
            }
            Self::Unavailable => output.write_str("browser session journal is unavailable"),
        }
    }
}
impl std::error::Error for JournalOpenError {}
impl From<SqlError> for JournalOpenError {
    fn from(error: SqlError) -> Self {
        match error {
            SqlError::Open(error) => Self::Open(error),
            SqlError::SchemaMismatch { .. } => Self::Unreadable {
                line: None,
                problem: "is at a schema version this build does not read",
            },
            SqlError::Conversion(_) => Self::Unreadable {
                line: None,
                problem: "holds a column of the wrong type",
            },
            SqlError::Deposed => Self::Deposed,
            SqlError::Unavailable(_)
            | SqlError::Unopened
            | SqlError::NotFound
            | SqlError::Constraint(_)
            | SqlError::Invalid(_) => Self::Unavailable,
        }
    }
}
impl From<AccessError> for JournalOpenError {
    fn from(_: AccessError) -> Self {
        Self::Unavailable
    }
}

pub fn retire_older_journal(directory: &std::path::Path) -> std::io::Result<bool> {
    match std::fs::remove_file(directory.join("browser-sessions.jsonl")) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Private append-only session journal. Each acknowledged write includes its audit
/// evidence and is synced before publication. A write failure fails closed until restart.
pub struct PersistentSessions(Arc<Mutex<State>>, Arc<Semaphore>);
impl PersistentSessions {
    pub fn open(journal: SqlStore, now: u64) -> Result<Self, JournalOpenError> {
        Self::open_bounded(journal, MAX_JOURNAL_BYTES, now)
    }

    fn open_bounded(
        journal: SqlStore,
        max_journal_bytes: u64,
        now: u64,
    ) -> Result<Self, JournalOpenError> {
        use JournalOpenError::{Unavailable, Unreadable};
        if max_journal_bytes == 0 {
            return Err(Unavailable);
        }
        let rows: Vec<(u64, String)> = journal
            .read(|tx| {
                let length = match tx.dialect() {
                    Dialect::Sqlite => "length(CAST(record AS BLOB))",
                    Dialect::Postgres => "octet_length(record)",
                };
                let sizes = tx.query_one(
                    &format!(
                        "SELECT CAST(coalesce(sum({length} + 1), 0) AS BIGINT), \
                         CAST(coalesce(max({length}), 0) AS BIGINT) FROM records"
                    ),
                    params![],
                )?;
                let (total, largest): (i64, i64) = (sizes.get(0)?, sizes.get(1)?);
                if u64::try_from(total).map_or(true, |total| total > max_journal_bytes) {
                    return Ok(Err("larger than a journal may grow"));
                }
                if !u64::try_from(largest).is_ok_and(record_fits) {
                    return Ok(Err("holds a record longer than a record may be"));
                }
                tx.query(
                    "SELECT sequence, record FROM records ORDER BY sequence",
                    params![],
                )?
                .into_iter()
                .map(|row| Ok((row.get::<u64>(0)?, row.get::<String>(1)?)))
                .collect::<Result<Vec<_>, SqlError>>()
                .map(Ok)
            })
            .map_err(JournalOpenError::from)?
            .map_err(|problem| Unreadable {
                line: None,
                problem,
            })?;
        let mut state = State {
            sessions: BTreeMap::new(),
            login_replacements: BTreeMap::new(),
            sequence: 0,
            journal: None,
            journal_bytes: 0,
            max_journal_bytes,
            healthy: true,
        };
        for (sequence, line) in rows {
            let unreadable = |problem| Unreadable {
                line: Some(sequence),
                problem,
            };
            if !record_fits(line.len() as u64) {
                return Err(unreadable("is longer than a record may be"));
            }
            state.journal_bytes += line.len() as u64 + 1;
            if state.journal_bytes > max_journal_bytes {
                return Err(Unreadable {
                    line: None,
                    problem: "larger than a journal may grow",
                });
            }
            let record: StoredRecord =
                serde_json::from_str(&line).map_err(|_| unreadable("is not a journal record"))?;
            let record = Record::stored(sequence, record)
                .map_err(|_| unreadable("holds a value that is not valid"))?;
            state
                .apply(&record)
                .map_err(|_| unreadable("is not a legal next step"))?;
        }
        state.journal = Some(journal);
        let swept: Vec<Change> = state
            .sessions
            .iter()
            .filter(|(_, session)| !session.is_plausible_at(now))
            .map(|(id, session)| Change {
                id: id.clone(),
                before: Some(session.clone()),
                after: None,
                reason: Reason::FutureRenewal,
                initiator: None,
            })
            .collect();
        state.commit(now, swept).map_err(|error| match error {
            CommitError::Refused(problem) => JournalOpenError::SweepRefused { problem },
            CommitError::Io => Unavailable,
        })?;
        Ok(Self(
            Arc::new(Mutex::new(state)),
            Arc::new(Semaphore::new(1)),
        ))
    }
    pub async fn remove_all(&self, now: u64, reason: RemovalReason) -> Result<usize, AccessError> {
        if reason != RemovalReason::Restored {
            return Err(AccessError::Unavailable);
        }
        self.run(move |state| {
            let changes: Vec<Change> = state
                .sessions
                .iter()
                .map(|(id, session)| Change {
                    id: id.clone(),
                    before: Some(session.clone()),
                    after: None,
                    reason: Reason::Restored,
                    initiator: None,
                })
                .collect();
            let ended = changes.len();
            state.commit(now, changes)?;
            Ok(ended)
        })
        .await
    }
    fn memory() -> Self {
        Self(
            Arc::new(Mutex::new(State {
                sessions: BTreeMap::new(),
                login_replacements: BTreeMap::new(),
                sequence: 0,
                journal: None,
                journal_bytes: 0,
                max_journal_bytes: u64::MAX,
                healthy: true,
            })),
            Arc::new(Semaphore::new(1)),
        )
    }
    fn run<T, F>(&self, operation: F) -> PortFuture<'static, T>
    where
        T: Send + 'static,
        F: FnOnce(&mut State) -> Result<T, AccessError> + Send + 'static,
    {
        let shared = self.0.clone();
        let blocking = self.1.clone();
        Box::pin(async move {
            let permit = blocking
                .acquire_owned()
                .await
                .map_err(|_| AccessError::Unavailable)?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut state = shared.lock().map_err(|_| AccessError::Unavailable)?;
                if !state.healthy {
                    return Err(AccessError::Unavailable);
                }
                operation(&mut state)
            })
            .await
            .map_err(|_| AccessError::Unavailable)?
        })
    }
}
impl State {
    fn apply(&mut self, record: &Record) -> Result<(), AccessError> {
        if record.sequence != self.sequence + 1
            || record.changes.is_empty()
            || record.changes.len() > 130
        {
            return Err(AccessError::Unavailable);
        }
        let sign_ins: Vec<_> = record
            .changes
            .iter()
            .filter(|change| matches!(change.reason, Reason::SignIn))
            .collect();
        let replacements: Vec<_> = record
            .changes
            .iter()
            .filter(|change| matches!(change.reason, Reason::Replaced))
            .collect();
        if sign_ins.len() > 1
            || replacements.len() > 1
            || (!replacements.is_empty() && sign_ins.len() != 1)
            || replacements
                .first()
                .zip(sign_ins.first())
                .is_some_and(|(replaced, sign_in)| replaced.id == sign_in.id)
        {
            return Err(AccessError::Unavailable);
        }
        let login_provenance = sign_ins.first().map(|sign_in| {
            (
                sign_in.id.clone(),
                replacements.first().and_then(|replaced| {
                    replaced
                        .before
                        .clone()
                        .map(|prior| (replaced.id.clone(), prior))
                }),
            )
        });
        let mut next = self.sessions.clone();
        let mut next_login_replacements = self.login_replacements.clone();
        for change in &record.changes {
            if change.before.as_ref().is_some_and(|s| {
                record.at < s.renewed_at() && !matches!(change.reason, Reason::FutureRenewal)
            }) || change.id.len() != 64
                || !change.id.bytes().all(|v| v.is_ascii_hexdigit())
                || next.get(&change.id) != change.before.as_ref()
            {
                return Err(AccessError::Unavailable);
            }
            let valid = match (&change.reason, &change.before, &change.after) {
                (Reason::SignIn, None, Some(after)) => {
                    after.created_at() == record.at
                        && after.renewed_at() == record.at
                        && change.initiator.as_ref() == Some(after.credential_id())
                }
                (Reason::Renewed, Some(before), Some(after)) => {
                    before.renewed_for_check(record.at).as_ref() == Some(after)
                        && before != after
                        && change.initiator.as_ref() == Some(before.credential_id())
                }
                (Reason::SignOut, Some(before), None) => {
                    change.initiator.as_ref() == Some(before.credential_id())
                }
                (Reason::AbandonedLogin, Some(before), None) => {
                    let restored = record.changes.iter().find_map(|candidate| {
                        matches!(candidate.reason, Reason::RestoredAfterAbandonedLogin)
                            .then(|| {
                                candidate
                                    .after
                                    .clone()
                                    .map(|session| (candidate.id.clone(), session))
                            })
                            .flatten()
                    });
                    // Provenance and restoration eligibility are separate questions.
                    //
                    // Eligibility is judged against the record's own instant, as
                    // `IdleExpired` and `Renewed` already are. What that instant
                    // may claim is bounded at `open`, which retires any live
                    // state a clock cannot vouch for. A remembered prior needs
                    // no such bound of its own: the record that replaced it
                    // carried it as a `before`, so it could not precede that
                    // record, and this one cannot precede that one either.
                    // The record must name the prior this login actually replaced,
                    // but a prior that is not restorable at this record's instant
                    // — outside its own active window, or whose ID a later
                    // transition already owns — is legitimately left where it is.
                    // Reclaiming the abandoned login must not depend on being
                    // able to resurrect what it replaced.
                    let remembered = self.login_replacements.get(&change.id);
                    let provenance = match (remembered, &restored) {
                        (Some(Some(prior)), Some(restored)) => prior == restored,
                        (Some(remembered), None) => {
                            remembered.as_ref().is_none_or(|(prior_id, prior)| {
                                !prior.is_active_at(record.at)
                                    || self.sessions.contains_key(prior_id)
                            })
                        }
                        _ => false,
                    };
                    change.initiator.is_none()
                        && provenance
                        && ((restored.is_none() && record.changes.len() == 1)
                            || (restored.is_some() && record.changes.len() == 2))
                        && restored
                            .as_ref()
                            .is_none_or(|(_, restored)| restored.origin() == before.origin())
                }
                (Reason::RestoredAfterAbandonedLogin, None, Some(after)) => {
                    let abandoned = record
                        .changes
                        .iter()
                        .find(|candidate| matches!(candidate.reason, Reason::AbandonedLogin));
                    change.initiator.is_none()
                        && record.changes.len() == 2
                        && after.is_active_at(record.at)
                        && abandoned.is_some_and(|abandoned| {
                            self.login_replacements.get(&abandoned.id)
                                == Some(&Some((change.id.clone(), after.clone())))
                        })
                }
                (Reason::IdleExpired, Some(before), None) => {
                    before.expiration_reason(record.at) == Some(RemovalReason::IdleExpired)
                        && change.initiator.is_none()
                }
                // The one transition whose `before` may postdate the record: it
                // exists precisely to retire state no clock could vouch for.
                // The condition is self-contained, so replaying this record
                // later under any clock reaches the same verdict.
                (Reason::FutureRenewal, Some(before), None) => {
                    !before.is_plausible_at(record.at) && change.initiator.is_none()
                }
                (
                    Reason::CredentialRevoked
                    | Reason::CredentialExpired
                    | Reason::InactiveMembership
                    | Reason::IdentityMismatch
                    | Reason::InvalidCredential,
                    Some(_),
                    None,
                ) => change.initiator.is_none(),
                (Reason::Restored, Some(_), None) => {
                    change.initiator.is_none()
                        && record.changes.len() == self.sessions.len()
                        && record
                            .changes
                            .iter()
                            .all(|each| matches!(each.reason, Reason::Restored))
                }
                (Reason::Replaced, Some(before), None) => record.changes.iter().any(|candidate| {
                    matches!(candidate.reason, Reason::SignIn)
                        && candidate.after.as_ref().is_some_and(|after| {
                            after.origin() == before.origin()
                                && change.initiator.as_ref() == Some(after.credential_id())
                        })
                }),
                _ => false,
            };
            if !valid {
                return Err(AccessError::Unavailable);
            }
            match &change.after {
                Some(value) => {
                    next.insert(change.id.clone(), value.clone());
                }
                None => {
                    next.remove(&change.id);
                }
            }
            if change.before.is_some() {
                next_login_replacements.remove(&change.id);
            }
        }
        if next.len() > 128 {
            return Err(AccessError::Unavailable);
        }
        self.sessions = next;
        if let Some((id, prior)) = login_provenance {
            next_login_replacements.insert(id, prior);
        }
        self.login_replacements = next_login_replacements;
        self.sequence = record.sequence;
        Ok(())
    }
    fn commit(&mut self, at: u64, changes: Vec<Change>) -> Result<(), CommitError> {
        if changes.is_empty() {
            return Ok(());
        }
        let record = Record {
            sequence: self.sequence + 1,
            at,
            changes,
        };
        // Validate using the same replay rules before touching the durable sink.
        let mut proposed = State {
            sessions: self.sessions.clone(),
            login_replacements: self.login_replacements.clone(),
            sequence: self.sequence,
            journal: None,
            journal_bytes: self.journal_bytes,
            max_journal_bytes: self.max_journal_bytes,
            healthy: true,
        };
        proposed
            .apply(&record)
            .map_err(|_| CommitError::Refused("it is not a legal next step"))?;
        let line = serde_json::to_string(&StoredRecord::from(&record))
            .map_err(|_| CommitError::Refused("it cannot be written as a record"))?;
        if !record_fits(line.len() as u64) {
            return Err(CommitError::Refused("it is longer than a record may be"));
        }
        let grown = self
            .journal_bytes
            .checked_add(line.len() as u64 + 1)
            .filter(|projected| *projected <= self.max_journal_bytes)
            .ok_or(CommitError::Refused("the journal has no room left for it"))?;
        if let Some(journal) = &self.journal {
            let appended = journal.write(|tx| {
                tx.execute(
                    "INSERT INTO records(sequence, record) VALUES(?1, ?2)",
                    params![record.sequence, line],
                )
            });
            if let Err(error) = appended {
                if matches!(error, SqlError::Deposed) {
                    tracing::error!("browser session store: a newer leader holds the journal");
                }
                self.healthy = false;
                return Err(CommitError::Io);
            }
        }
        self.journal_bytes = grown;
        self.sessions = proposed.sessions;
        self.login_replacements = proposed.login_replacements;
        self.sequence = proposed.sequence;
        Ok(())
    }
}
impl SessionStore for PersistentSessions {
    fn insert<'a>(
        &'a self,
        id: String,
        session: BrowserSessionState,
        prior: Option<String>,
        now: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        self.run(move |state| {
            if prior
                .as_ref()
                .is_some_and(|prior_id| !state.sessions.contains_key(prior_id))
            {
                return Err(AccessError::InvalidCredential);
            }
            let replaced = prior.as_ref().and_then(|prior_id| {
                state
                    .sessions
                    .get(prior_id)
                    .filter(|session| session.expiration_reason(now).is_none())
                    .cloned()
                    .map(|session| (prior_id.clone(), session))
            });
            let mut changes = Vec::new();
            for (key, value) in &state.sessions {
                if value.expiration_reason(now).is_some() || prior.as_deref() == Some(key.as_str())
                {
                    let expiration = value.expiration_reason(now);
                    changes.push(Change {
                        id: key.clone(),
                        before: Some(value.clone()),
                        after: None,
                        reason: expiration.map_or(Reason::Replaced, Reason::from),
                        initiator: if expiration.is_some() {
                            None
                        } else {
                            Some(session.credential_id().clone())
                        },
                    });
                }
            }
            if state.sessions.len() - changes.len() >= 128 || state.sessions.contains_key(&id) {
                return Err(AccessError::Unavailable);
            }
            changes.push(Change {
                id,
                before: None,
                after: Some(session.clone()),
                reason: Reason::SignIn,
                initiator: Some(session.credential_id().clone()),
            });
            state.commit(now, changes)?;
            Ok(replaced)
        })
    }
    fn get<'a>(&'a self, id: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        self.run(move |state| Ok(state.sessions.get(&id).cloned()))
    }
    fn remove<'a>(
        &'a self,
        id: String,
        now: u64,
        reason: RemovalReason,
        initiator: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        self.run(move |state| {
            let Some(before) = state.sessions.get(&id).cloned() else {
                return Ok(());
            };
            let expected_initiator =
                (reason == RemovalReason::SignOut).then(|| before.credential_id().clone());
            if initiator != expected_initiator {
                return Err(AccessError::IdentityMismatch);
            }
            let reason = Reason::from(reason);
            Ok(state.commit(
                now,
                vec![Change {
                    id,
                    before: Some(before),
                    after: None,
                    reason,
                    initiator,
                }],
            )?)
        })
    }
    fn renew<'a>(
        &'a self,
        id: String,
        now: u64,
        initiator: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        self.run(move |state| {
            let before = state
                .sessions
                .get(&id)
                .cloned()
                .ok_or(AccessError::InvalidCredential)?;
            if &initiator != before.credential_id() {
                return Err(AccessError::IdentityMismatch);
            }
            let after = before
                .renewed_for_check(now)
                .ok_or(AccessError::InvalidCredential)?;
            // Renew at most hourly; the returned cookie always uses the stored deadline.
            if after == before {
                return Ok(before);
            }
            state.commit(
                now,
                vec![Change {
                    id,
                    before: Some(before),
                    after: Some(after.clone()),
                    reason: Reason::Renewed,
                    initiator: Some(initiator),
                }],
            )?;
            Ok(after)
        })
    }

    fn abandon_login<'a>(
        &'a self,
        id: String,
        prior: Option<(String, BrowserSessionState)>,
        now: u64,
    ) -> PortFuture<'a, ()> {
        self.run(move |state| {
            let Some(abandoned) = state.sessions.get(&id).cloned() else {
                return Ok(());
            };
            if state.login_replacements.get(&id) != Some(&prior) {
                return Err(AccessError::IdentityMismatch);
            }
            let mut changes = vec![Change {
                id,
                before: Some(abandoned),
                after: None,
                reason: Reason::AbandonedLogin,
                initiator: None,
            }];
            if let Some((prior_id, prior)) = prior.filter(|(_, session)| session.is_active_at(now))
            {
                match state.sessions.get(&prior_id) {
                    Some(existing) if existing == &prior => {}
                    Some(_) => {
                        // A competing transition now owns this ID. The undisclosed
                        // login is still reclaimed without replacing newer state.
                    }
                    None => changes.push(Change {
                        id: prior_id,
                        before: None,
                        after: Some(prior),
                        reason: Reason::RestoredAfterAbandonedLogin,
                        initiator: None,
                    }),
                }
            }
            Ok(state.commit(now, changes)?)
        })
    }
}
/// Isolated adapter for tests; uses the same transition validation as persistence.
pub struct MemorySessions(PersistentSessions);
impl Default for MemorySessions {
    fn default() -> Self {
        Self(PersistentSessions::memory())
    }
}
impl SessionStore for MemorySessions {
    fn insert<'a>(
        &'a self,
        id: String,
        s: BrowserSessionState,
        p: Option<String>,
        now: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
        self.0.insert(id, s, p, now)
    }
    fn get<'a>(&'a self, id: String) -> PortFuture<'a, Option<BrowserSessionState>> {
        self.0.get(id)
    }
    fn remove<'a>(
        &'a self,
        id: String,
        now: u64,
        r: RemovalReason,
        initiator: Option<CredentialId>,
    ) -> PortFuture<'a, ()> {
        self.0.remove(id, now, r, initiator)
    }
    fn renew<'a>(
        &'a self,
        id: String,
        now: u64,
        initiator: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState> {
        self.0.renew(id, now, initiator)
    }
    fn abandon_login<'a>(
        &'a self,
        id: String,
        prior: Option<(String, BrowserSessionState)>,
        now: u64,
    ) -> PortFuture<'a, ()> {
        self.0.abandon_login(id, prior, now)
    }
}

#[cfg(test)]
pub(crate) mod journal_fixture {
    use super::SCHEMA;
    use nessa_sql::{params, SqlError, SqlStore};

    pub(crate) struct PrivateDirectory {
        _root: tempfile::TempDir,
        path: std::path::PathBuf,
    }

    impl PrivateDirectory {
        pub(crate) fn path(&self) -> &std::path::Path {
            &self.path
        }
    }

    pub(crate) fn private_directory() -> PrivateDirectory {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("private");
        nessa_local_storage::create_directory(&path).unwrap();
        PrivateDirectory { _root: root, path }
    }

    pub(crate) fn journal(path: impl AsRef<std::path::Path>) -> SqlStore {
        SqlStore::sqlite(path.as_ref(), SCHEMA, nessa_sql::Epoch::new(1).unwrap()).unwrap()
    }
    pub(crate) fn opened_at(
        path: impl AsRef<std::path::Path>,
        epoch: u64,
    ) -> Result<SqlStore, super::JournalOpenError> {
        Ok(SqlStore::sqlite(
            path.as_ref(),
            SCHEMA,
            nessa_sql::Epoch::new(epoch).unwrap(),
        )?)
    }
    pub(crate) fn schema_mismatch() -> super::JournalOpenError {
        SqlError::SchemaMismatch {
            found: 9,
            expected: 1,
        }
        .into()
    }
    pub(crate) fn journal_text(path: impl AsRef<std::path::Path>) -> Result<String, SqlError> {
        journal(path.as_ref()).read(|tx| {
            let mut text = String::new();
            for row in tx.query("SELECT record FROM records ORDER BY sequence", params![])? {
                text.push_str(&row.get::<String>(0)?);
                text.push('\n');
            }
            Ok(text)
        })
    }
    pub(crate) fn write_journal(
        path: impl AsRef<std::path::Path>,
        text: impl AsRef<str>,
    ) -> Result<(), SqlError> {
        let rows: Vec<(u64, &str)> = text
            .as_ref()
            .lines()
            .enumerate()
            .map(|(index, line)| (index as u64 + 1, line))
            .collect();
        write_rows(path, &rows)
    }
    pub(crate) fn write_rows(
        path: impl AsRef<std::path::Path>,
        rows: &[(u64, &str)],
    ) -> Result<(), SqlError> {
        journal(path.as_ref()).write(|tx| {
            tx.execute("DELETE FROM records", params![])?;
            for (sequence, line) in rows {
                tx.execute(
                    "INSERT INTO records(sequence, record) VALUES(?1, ?2)",
                    params![*sequence, *line],
                )?;
            }
            Ok(())
        })
    }
    pub(crate) fn journal_len(path: impl AsRef<std::path::Path>) -> u64 {
        journal_text(path.as_ref()).unwrap().len() as u64
    }
}

#[cfg(test)]
#[path = "../../../tests/browser_session/persistence.rs"]
mod tests;
